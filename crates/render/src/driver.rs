//! The driver (`docs/06`, The driver): the loop that decides when a tick
//! runs. Plain Rust — no Bevy type — so it is tested headless; `app.rs`
//! calls [`Driver::advance`] once per frame with the wall-clock delta.
//!
//! With an [`Exchange`] the same loop is a peer of a match: it sends its
//! own sets and hashes, takes the others' sets into the log, stalls until
//! every set for the next tick is in hand (Q12), and stops on the first
//! tick two peers hash differently. Without one it is single-player, which
//! is lockstep with one peer.
//!
//! A replay is not a match and is not played by that loop (`docs/06`, The
//! driver): the driver then holds the replay's playback, a fork, and steps
//! it a tick at a time at the viewer's pace, sending no command.
//!
//! The debugger's half of the driver is [`crate::debug`]: the watches it
//! passes to `sim.step`, the states it saves, and the fork it opens.

use crate::debug::Debugger;
use crate::palette::Debugging;
use crate::playback::Viewer;
use net::CommandLog;
use net::exchange::{Event, Exchange};
use net::tcp::{MatchIdentity, Session};
use net::wire::Message;
use sim::snapshot::Snapshot;
use sim::{Command, CommandKind, Data, Map, Sim, StepReport, TeamId, TilePos};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Own hashes kept for comparing against a peer's late-arriving one.
const HASHES_KEPT: u64 = 4096;

/// How long one frame may spend on a replay's seek before it draws, and
/// how many ticks it runs between looks at the clock.
const SEEK_FRAME: std::time::Duration = std::time::Duration::from_millis(12);
const SEEK_CHUNK: u64 = 16;

/// What the driver drives: a match's sim, or a replay's playback.
pub(crate) enum Engine {
    Match(Box<Sim>),
    Replay(Box<Viewer>),
}

/// The last two completed-tick snapshots and the real time since the last.
pub struct Snapshots {
    pub prev: Option<Snapshot>,
    pub cur: Snapshot,
    /// Seconds since `cur` was published, for interpolation (Q6).
    pub since: f64,
}

impl Snapshots {
    /// The fraction of the current tick that has elapsed, in `0..=1`.
    pub fn fraction(&self, speed: u64) -> f32 {
        if speed == 0 {
            return 1.0;
        }
        (self.since * speed as f64).clamp(0.0, 1.0) as f32
    }
}

/// A tick whose sets have not all arrived, past `stall_report_ticks`
/// (Q12, Q38): the peers awaited and how long this driver has waited.
#[derive(Debug, Clone, PartialEq)]
pub struct Stall {
    /// The lowest tick the driver waits on a set for: the next one, or,
    /// paused, one of those up to the tick that carries the command.
    pub tick: u64,
    /// The peers whose set for that tick is missing.
    pub awaited: Vec<TeamId>,
    /// Real seconds waited so far.
    pub waited: f64,
}

impl Stall {
    /// The awaited peers as a list for the screen: `team 1, team 2`.
    pub fn peers(&self) -> String {
        self.awaited
            .iter()
            .map(|t| format!("team {}", t.0))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Two peers disagree about the match (`docs/06`, The state hash): the
/// driver runs no further tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Desync {
    /// The tick the peers disagree on.
    pub tick: u64,
    /// This peer's hash for that tick, when the disagreement is over a
    /// hash; a refused set disagrees before any hash exists.
    pub own: Option<u64>,
    /// The report, naming the tick, the peer and both hashes.
    pub report: String,
}

pub struct Driver {
    pub(crate) engine: Engine,
    pub log: CommandLog,
    /// The last completed tick.
    pub tick: u64,
    /// Ticks per real second; `0` is pause (Q6). On a replay this is the
    /// viewer's pace, which no command sets.
    pub speed: u64,
    pub delay: u64,
    pub stall_report_ticks: u64,
    /// The team the player commands.
    pub player: TeamId,
    /// Peers whose sets are local — the player and every scripted team —
    /// and therefore always in hand.
    local_peers: BTreeSet<TeamId>,
    /// The teams the driver loaded scripts for, whose commands a pause
    /// does not run to (Q55 rule 13). `local_peers` is no such test: in
    /// single-player it also holds every team that is nobody's.
    scripted_teams: BTreeSet<TeamId>,
    pub(crate) accumulated: f64,
    /// Real seconds spent waiting on a missing set.
    stalled: f64,
    pub stall: Option<Stall>,
    pub snapshots: Snapshots,
    pub last_report: StepReport,
    pub ended: Option<Option<TeamId>>,
    /// Commands the player submitted, for the log view.
    pub submitted: Vec<Command>,
    pub map_name: String,
    /// The map's bytes, which with the log are the replay (Q36).
    pub(crate) map_text: String,
    /// The map's south-west and north-east corners, for the view's frame.
    pub bounds: (TilePos, TilePos),
    /// The other peers, if this is a match; none in single-player.
    exchange: Option<Box<dyn Exchange>>,
    /// The peers whose sets arrive through the exchange.
    pub remote_peers: BTreeSet<TeamId>,
    /// The last tick whose local sets have been sent; a submission can no
    /// longer target it.
    sent_through: Option<u64>,
    own_hashes: BTreeMap<u64, u64>,
    /// Hashes peers reported for ticks this driver has not completed yet.
    peer_hashes: BTreeMap<(u64, TeamId), u64>,
    /// Two peers hashed a tick differently: the report, and the driver
    /// runs no further tick (`docs/06`, The state hash).
    pub desync: Option<Desync>,
    /// What happened on the exchange, for the log view; drained by it.
    pub events: Vec<String>,
    /// Peer hashes compared against this driver's own, so a test can tell
    /// agreement from silence.
    pub hashes_compared: u64,
    /// The tick a replay's seek is on its way to.
    pub seeking: Option<u64>,
    /// The speed the map starts at: what a fork's *run* goes at until the
    /// debugger window sets another.
    pub start_speed: u64,
    /// The debugger (`docs/07`, Debugging): watches, saved states, hits
    /// and the open fork.
    pub debug: Debugger,
}

impl Driver {
    /// A single-player match on `map`: the player as team 0, and scripted
    /// teams from `opposition` directories in team order for the rest.
    pub fn new(
        map_text: &str,
        opposition: &[&Path],
        player_opening: Vec<CommandKind>,
    ) -> Result<Driver, String> {
        Driver::build(map_text, opposition, TeamId(0), player_opening, None)
    }

    /// A peer of a match: the player as `player`, scripted teams from
    /// `opposition` in team order from 1 (the host's; a joiner passes none),
    /// and every other team's sets arriving through `exchange`.
    pub fn with_exchange(
        map_text: &str,
        opposition: &[&Path],
        player: TeamId,
        player_opening: Vec<CommandKind>,
        exchange: Box<dyn Exchange>,
    ) -> Result<Driver, String> {
        Driver::build(map_text, opposition, player, player_opening, Some(exchange))
    }

    /// What two peers must agree on before a match: the map's bytes and
    /// the delay (`docs/06`, The command log).
    pub fn identity(map_text: &str) -> Result<MatchIdentity, String> {
        let data = Data::load().map_err(|e| e.to_string())?;
        let mut h = sim::hash::Fnv1a::new();
        h.write_str(map_text);
        Ok(MatchIdentity {
            map_hash: h.finish(),
            delay: data.net.delay,
        })
    }

    /// The map's teams that are neither the player's nor scripted: the
    /// ones a host waits for.
    pub fn remote_teams(map_text: &str, opposition_count: usize) -> Result<Vec<TeamId>, String> {
        let data = Data::load().map_err(|e| e.to_string())?;
        let map = Map::parse(map_text, &data).map_err(|e| e.to_string())?;
        let first = opposition_count.saturating_add(1) as u32;
        Ok((first..map.teams.len() as u32).map(TeamId).collect())
    }

    /// Host a match on `addr`: wait for a peer per remote team, then build
    /// the driver as team 0 with the scripted opposition.
    pub fn host(
        map_text: &str,
        opposition: &[&Path],
        player_opening: Vec<CommandKind>,
        addr: &str,
        progress: impl FnMut(&str),
    ) -> Result<Driver, String> {
        let session = Driver::host_handshake(map_text, opposition.len(), addr, progress)?;
        Driver::with_exchange(
            map_text,
            opposition,
            TeamId(0),
            player_opening,
            Box::new(session),
        )
    }

    /// The host's half of [`Driver::host`] that blocks: listen on `addr`
    /// until a peer has joined for every remote team. It holds no sim, so
    /// it can run off the main thread while the window stays live.
    pub fn host_handshake(
        map_text: &str,
        opposition_count: usize,
        addr: &str,
        progress: impl FnMut(&str),
    ) -> Result<Session, String> {
        let remote = Driver::remote_teams(map_text, opposition_count)?;
        if remote.is_empty() {
            return Err(format!(
                "the map has no team left for a peer once the player and {opposition_count} scripted team(s) are seated"
            ));
        }
        let identity = Driver::identity(map_text)?;
        let (session, _) = net::tcp::host(addr, TeamId(0), &remote, identity, progress)?;
        Ok(session)
    }

    /// Join a match at `addr` as whichever team the host assigns.
    pub fn join(
        map_text: &str,
        player_opening: Vec<CommandKind>,
        addr: &str,
    ) -> Result<Driver, String> {
        let session = Driver::join_handshake(map_text, addr)?;
        let me = session.me;
        Driver::with_exchange(map_text, &[], me, player_opening, Box::new(session))
    }

    /// The joiner's half of [`Driver::join`] that blocks: connect, offer
    /// the map, and take a team the map has.
    pub fn join_handshake(map_text: &str, addr: &str) -> Result<Session, String> {
        let data = Data::load().map_err(|e| e.to_string())?;
        let map = Map::parse(map_text, &data).map_err(|e| e.to_string())?;
        let teams: Vec<TeamId> = (0..map.teams.len() as u32).map(TeamId).collect();
        let identity = Driver::identity(map_text)?;
        let session = net::tcp::join(addr, identity, &teams)?;
        if !teams.contains(&session.me) {
            return Err(format!(
                "the host seated this peer as team {}, which the map lacks",
                session.me.0
            ));
        }
        Ok(session)
    }

    fn build(
        map_text: &str,
        opposition: &[&Path],
        player: TeamId,
        player_opening: Vec<CommandKind>,
        exchange: Option<Box<dyn Exchange>>,
    ) -> Result<Driver, String> {
        let data = Data::load().map_err(|e| e.to_string())?;
        let map = Map::parse(map_text, &data).map_err(|e| e.to_string())?;
        let teams: Vec<TeamId> = (0..map.teams.len() as u32).map(TeamId).collect();
        if !teams.contains(&player) {
            return Err(format!(
                "the map has {} teams; none is team {}",
                teams.len(),
                player.0
            ));
        }
        let mut log = CommandLog::new(teams.iter().copied());
        let mut local_peers: BTreeSet<TeamId> = BTreeSet::new();
        local_peers.insert(player);
        let mut scripted = Vec::new();
        let mut scripted_teams: BTreeSet<TeamId> = BTreeSet::new();
        for (i, dir) in opposition.iter().enumerate() {
            let team = TeamId(i as u32 + 1);
            if !teams.contains(&team) || team == player {
                return Err(format!(
                    "the map has {} teams; no room for opposition {}",
                    teams.len(),
                    dir.display()
                ));
            }
            let script = sim::script::Script::load(dir)?;
            scripted.extend(script.resolve(team, map.teams[team.0 as usize][0]));
            local_peers.insert(team);
            scripted_teams.insert(team);
        }
        let remote_peers: BTreeSet<TeamId> = match &exchange {
            Some(x) => x.peers().into_iter().collect(),
            None => BTreeSet::new(),
        };
        let unseated: Vec<TeamId> = teams
            .iter()
            .copied()
            .filter(|t| !local_peers.contains(t) && !remote_peers.contains(t))
            .collect();
        if exchange.is_some() && !unseated.is_empty() {
            return Err(format!(
                "no peer for team(s) {}",
                unseated
                    .iter()
                    .map(|t| t.0.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if exchange.is_none() {
            // Single-player: every team not scripted is the player's
            // silent partner — its sets are empty and always in hand.
            local_peers.extend(unseated);
        }
        let map_name = map.name.clone();
        let bounds = map.bounds();
        let speed = map.speed;
        let sim = Sim::new(map);
        for c in &scripted {
            sim.validate(c)?;
            log.push(c.clone());
        }
        for kind in player_opening {
            let c = Command::new(0, player, 0, kind);
            sim.validate(&c)?;
            log.push(c);
        }
        let cur = sim.snapshot();
        Ok(Driver {
            engine: Engine::Match(Box::new(sim)),
            log,
            tick: 0,
            speed,
            delay: data.net.delay,
            stall_report_ticks: data.net.stall_report_ticks,
            player,
            local_peers,
            scripted_teams,
            accumulated: 0.0,
            stalled: 0.0,
            stall: None,
            snapshots: Snapshots {
                prev: None,
                cur,
                since: 0.0,
            },
            last_report: StepReport::default(),
            ended: None,
            submitted: Vec::new(),
            map_name,
            map_text: map_text.to_string(),
            bounds,
            exchange,
            remote_peers,
            sent_through: None,
            own_hashes: BTreeMap::new(),
            peer_hashes: BTreeMap::new(),
            desync: None,
            events: Vec::new(),
            hashes_compared: 0,
            seeking: None,
            start_speed: speed,
            debug: Debugger::new(crate::palette::Interface::load()?.debugging),
        })
    }

    /// A replay opened to watch (`docs/07`, The match): its playback,
    /// standing before tick 1, drawn in the view of the team that saved it
    /// or of the first team. It starts at the map's speed; from there the
    /// pace is the viewer's.
    pub fn open_replay(replay: replay::Replay, tuning: Debugging) -> Result<Driver, String> {
        let data = Data::load().map_err(|e| e.to_string())?;
        let map = Map::parse(&replay.map, &data)
            .map_err(|e| format!("the replay's map does not load: {e}"))?;
        let teams = (0..map.teams.len() as u32).map(TeamId);
        let log = CommandLog::new(teams);
        let map_name = map.name.clone();
        let bounds = map.bounds();
        let speed = map.speed;
        let map_text = replay.map.clone();
        let viewer = Viewer::open(replay, tuning)?;
        let cur = viewer.snapshot();
        let own_hashes = BTreeMap::from([(0, viewer.state_hash())]);
        Ok(Driver {
            player: viewer.team(),
            engine: Engine::Replay(Box::new(viewer)),
            log,
            tick: 0,
            speed,
            delay: 0,
            stall_report_ticks: data.net.stall_report_ticks,
            local_peers: BTreeSet::new(),
            scripted_teams: BTreeSet::new(),
            accumulated: 0.0,
            stalled: 0.0,
            stall: None,
            snapshots: Snapshots {
                prev: None,
                cur,
                since: 0.0,
            },
            last_report: StepReport::default(),
            ended: None,
            submitted: Vec::new(),
            map_name,
            map_text,
            bounds,
            exchange: None,
            remote_peers: BTreeSet::new(),
            sent_through: None,
            own_hashes,
            peer_hashes: BTreeMap::new(),
            desync: None,
            events: Vec::new(),
            hashes_compared: 0,
            seeking: None,
            start_speed: speed,
            debug: Debugger::new(tuning),
        })
    }

    /// The replay's playback, when this driver plays one.
    pub fn viewer(&self) -> Option<&Viewer> {
        match &self.engine {
            Engine::Match(_) => None,
            Engine::Replay(v) => Some(v),
        }
    }

    pub fn is_replay(&self) -> bool {
        self.viewer().is_some()
    }

    /// The winner, or `None` for a draw, once the match is over — or once
    /// a replay's playback stands where its match was. `ended` is the
    /// match's alone: a replay finishing ends nothing.
    pub fn outcome(&self) -> Option<Option<TeamId>> {
        match &self.engine {
            Engine::Match(_) => self.ended,
            Engine::Replay(v) => v.ended(),
        }
    }

    /// Set a replay's pace: ticks per real second, `0` pausing it. The
    /// viewer's alone, so it is no command; a match's speed is.
    pub fn set_pace(&mut self, speed: u64) -> Result<(), String> {
        if !self.is_replay() {
            return Err("a match's speed is set by a command".into());
        }
        self.speed = speed;
        self.accumulated = 0.0;
        Ok(())
    }

    /// Ask a replay's playback to stand at the end of `tick`, or of its
    /// last tick if that is earlier; [`Driver::advance`] moves it there.
    pub fn seek(&mut self, tick: u64) -> Result<(), String> {
        let Some(v) = self.viewer() else {
            return Err("only a replay seeks".into());
        };
        self.seeking = Some(tick.min(v.ticks()));
        Ok(())
    }

    /// Submit a command from the player: validated as a peer would, agreed
    /// for `tick + delay`, and forgotten — what the player sees is the
    /// sim's answer, `delay` ticks later. Returns the agreed tick. A set
    /// already sent to the peers is final, so a submission during a stall
    /// lands on the first tick still open.
    pub fn submit(&mut self, kind: CommandKind) -> Result<u64, String> {
        let Engine::Match(sim) = &self.engine else {
            return Err("a replay sends no command".into());
        };
        let tick = self.next_open_tick();
        let c = Command::new(tick, self.player, 0, kind);
        sim.validate(&c)?;
        // Paint and overlay only on ground the team has seen (Q49): the
        // sim drops a mark that fails this on its tick, so refuse it here,
        // where the player can be told why.
        if let CommandKind::Mark { at, plan, .. } = &c.kind {
            self.may_plan(*at, *plan)?;
        }
        self.submitted.push(c.clone());
        self.log.push(c);
        Ok(tick)
    }

    /// The tick a submission made now is agreed for: `delay` ticks on, or
    /// the first tick whose set has not been sent, whichever is later — so
    /// a resign during a stall can say where it lands (Q38).
    pub fn next_open_tick(&self) -> u64 {
        let open = self.sent_through.map_or(0, |t| t.saturating_add(1));
        self.tick.saturating_add(self.delay).max(open)
    }

    /// The player's own state hash, for the display: the one stored when
    /// the tick ran. The hash walks every machine's execution state, so
    /// computing it again each frame cost more than the tick (I6); only
    /// before the first tick, or once the stored one has aged out, is it
    /// computed here.
    pub fn state_hash(&self) -> u64 {
        match &self.engine {
            Engine::Match(sim) => self
                .own_hashes
                .get(&self.tick)
                .copied()
                .unwrap_or_else(|| sim.state_hash()),
            Engine::Replay(v) => self
                .own_hashes
                .get(&self.tick)
                .copied()
                .unwrap_or_else(|| v.state_hash()),
        }
    }

    /// Every local peer's set for every tick through `tick` is in hand by
    /// construction, and sent to the peers once — after which nothing may
    /// be added to it. An empty set is sent explicitly (Q12). A tick
    /// already sent is not sent again, and `sent_through` never moves back:
    /// a paused driver sends ahead of the tick it waits on (P15).
    fn flush_local_sets(&mut self, tick: u64) {
        if self.sent_through.is_some_and(|sent| sent >= tick) {
            return;
        }
        let from = self.sent_through.map_or(0, |t| t.saturating_add(1));
        for t in from..=tick {
            for peer in self.local_peers.clone() {
                if !self.log.has_set(peer, t) {
                    self.log.submit_set(peer, t, vec![]);
                }
                if let Some(x) = &mut self.exchange {
                    let commands: Vec<Command> = self
                        .log
                        .sets_for(t)
                        .into_iter()
                        .filter(|c| c.sender == peer)
                        .collect();
                    x.send(&Message::Set {
                        sender: peer,
                        tick: t,
                        commands,
                    });
                }
            }
        }
        self.sent_through = Some(tick);
    }

    /// Take what the peers sent: their sets into the log, their hashes
    /// against this driver's own, their goodbyes out of the awaited set.
    /// Once a desync is recorded no set is taken, in that frame's batch or
    /// any later: the match has stopped, and the log is as it stood. A
    /// hash is still compared and a goodbye still heeded, which change
    /// neither the log nor the first report.
    fn receive(&mut self) {
        let Some(x) = &mut self.exchange else { return };
        let events = x.poll();
        'batch: for e in events {
            match e {
                Event::Message(Message::Set {
                    sender,
                    tick,
                    commands,
                }) => {
                    if !self.remote_peers.contains(&sender) {
                        continue;
                    }
                    // A desync stops the match (`docs/06`, The state hash):
                    // no tick runs after one, so a set that arrives after
                    // it is applied by nobody and is dropped.
                    if self.desync.is_some() {
                        continue;
                    }
                    // A sender's set for a tick is taken once, and before
                    // the tick runs (`docs/06`, The command log): no
                    // honest peer sends another, and nothing of one enters
                    // the log, which holds what every peer applied. Tick 0
                    // is never stepped: its set has run once tick 1 has.
                    let refused = if self.tick > 0 && tick <= self.tick {
                        Some("the tick has already run")
                    } else if self.log.has_set(sender, tick) {
                        Some("its set for that tick is already in hand")
                    } else {
                        None
                    };
                    if let Some(why) = refused {
                        let report = format!(
                            "team {} sent a set for tick {tick} this peer refuses: {why}",
                            sender.0
                        );
                        self.events.push(report.clone());
                        self.desync.get_or_insert(Desync {
                            tick,
                            own: None,
                            report,
                        });
                        // The rest of the batch is read as what arrives
                        // after a desync is: a peer leaving is among it.
                        continue 'batch;
                    }
                    for c in &commands {
                        let checked = match &self.engine {
                            Engine::Match(sim) => sim.validate(c),
                            Engine::Replay(_) => Err("a replay takes no set".to_string()),
                        };
                        if let Err(err) = checked {
                            // Every peer validates at submission, so a set
                            // this peer refuses means the peers disagree
                            // on the match itself.
                            let report = format!(
                                "team {} sent a command for tick {tick} this peer refuses: {err}",
                                sender.0
                            );
                            self.events.push(report.clone());
                            self.desync.get_or_insert(Desync {
                                tick,
                                own: None,
                                report,
                            });
                            continue 'batch;
                        }
                    }
                    self.log.submit_set(sender, tick, commands);
                }
                Event::Message(Message::Hash { sender, tick, hash }) => {
                    if !self.remote_peers.contains(&sender) {
                        continue;
                    }
                    match self.own_hashes.get(&tick) {
                        Some(own) => self.compare(tick, sender, *own, hash),
                        None => {
                            self.peer_hashes.insert((tick, sender), hash);
                        }
                    }
                }
                Event::Message(Message::Bye { sender }) | Event::Lost(sender) => {
                    if self.remote_peers.remove(&sender) {
                        self.log.close(sender);
                        self.events.push(format!(
                            "team {} left; its sets are no longer awaited",
                            sender.0
                        ));
                    }
                }
                Event::Message(_) => {}
            }
        }
    }

    fn compare(&mut self, tick: u64, peer: TeamId, own: u64, theirs: u64) {
        self.hashes_compared = self.hashes_compared.saturating_add(1);
        if own != theirs {
            let report = format!(
                "desync at tick {tick}: this peer hashed {own:016x}, team {} hashed {theirs:016x}",
                peer.0
            );
            self.events.push(report.clone());
            self.desync.get_or_insert(Desync {
                tick,
                own: Some(own),
                report,
            });
        }
    }

    /// Whether this driver is a peer of a match rather than single-player.
    pub fn is_networked(&self) -> bool {
        self.exchange.is_some()
    }

    fn run_tick(&mut self) {
        let Engine::Match(sim) = &mut self.engine else {
            return;
        };
        let t = self.tick.saturating_add(1);
        let mut commands = if t == 1 {
            self.log.sets_for(0)
        } else {
            Vec::new()
        };
        commands.extend(self.log.sets_for(t));
        let report = sim.step(&commands, self.debug.watches());
        if let Some(s) = report.speed {
            self.speed = s;
        }
        if report.ended.is_some() {
            self.ended = report.ended;
        }
        let hits = report.hits.clone();
        self.last_report = report;
        self.tick = t;
        // A tick ran, so whatever set was awaited has arrived: the stall
        // clock restarts from here, not from the last frame that ran no tick.
        self.stalled = 0.0;
        self.stall = None;
        let hash = sim.state_hash();
        let cur = sim.snapshot();
        self.own_hashes.insert(t, hash);
        if let Some(old) = t.checked_sub(HASHES_KEPT) {
            self.own_hashes.remove(&old);
        }
        if let Some(x) = &mut self.exchange {
            x.send(&Message::Hash {
                sender: self.player,
                tick: t,
                hash,
            });
        }
        let pending: Vec<(TeamId, u64)> = self
            .peer_hashes
            .range((t, TeamId(0))..=(t, TeamId(u32::MAX)))
            .map(|((_, p), h)| (*p, *h))
            .collect();
        for (peer, theirs) in pending {
            self.peer_hashes.remove(&(t, peer));
            self.compare(t, peer, hash, theirs);
        }
        let prev = std::mem::replace(&mut self.snapshots.cur, cur);
        self.snapshots.prev = Some(prev);
        self.snapshots.since = 0.0;
        self.after_tick(hits);
    }

    /// Whether every peer's set for `tick` is in hand, sending the local
    /// peers' first. The first tick also needs the opening sets (tick 0).
    fn ready(&mut self, tick: u64) -> bool {
        self.flush_local_sets(tick);
        (tick != 1 || self.log.have_all_sets(0)) && self.log.have_all_sets(tick)
    }

    /// One frame of the driver loop `docs/06` specifies, `dt` real seconds.
    pub fn advance(&mut self, dt: f64) {
        // The fork is no part of the match: it runs whether the match
        // does, is over, or has stopped on a desync.
        self.run_fork(dt);
        if self.is_replay() {
            return self.play(dt);
        }
        self.receive();
        if self.ended.is_some() || self.desync.is_some() {
            return;
        }
        self.snapshots.since += dt;
        if self.speed == 0 {
            // Paused: run exactly the ticks up to the next one that carries
            // a player's command, without the clock (Q32); a scripted
            // team's commands, in the log since the match began, are no
            // reason to run (Q55).
            let Some(target) = self
                .log
                .next_tick_with_a_player_command(self.tick, &self.scripted_teams)
            else {
                return;
            };
            // This driver's own sets go out through the command's tick
            // before any tick is waited on (P15): the set that carries the
            // command is how a peer learns there is a tick to run to, and
            // a peer that learns it sends its own, empty ones the same
            // way, which are what this driver then waits for.
            self.flush_local_sets(target);
            let all_ready = (self.tick.saturating_add(1)..=target).all(|t| self.ready(t));
            if !all_ready {
                self.stall(dt, target);
                return;
            }
            // A tick that ends the match or finds a desync is the last.
            while self.tick < target && self.ended.is_none() && self.desync.is_none() {
                self.run_tick();
            }
            self.stalled = 0.0;
            self.stall = None;
            return;
        }
        self.accumulated += dt;
        let mut period = 1.0 / self.speed as f64;
        // A frame far longer than a tick runs a bounded number of ticks, so
        // a stalled window catches up gracefully instead of freezing.
        let mut ran = 0u32;
        while self.accumulated >= period && ran < 64 {
            let next = self.tick.saturating_add(1);
            if !self.ready(next) {
                self.stall(dt, next);
                return;
            }
            self.run_tick();
            self.accumulated -= period;
            ran += 1;
            // A tick that ends the match or finds a desync is the last.
            if self.ended.is_some() || self.desync.is_some() {
                break;
            }
            // The speed is taken afresh for every tick (`docs/06`, The
            // driver), so the tick a `SetSpeed` lands on is the last the
            // frame runs at the old speed (P24). A pause ends the frame
            // there and keeps none of its time: paused, the clock is not
            // consulted, and every peer stops on that tick whatever its
            // frames. Another speed paces what is left of the frame.
            if self.speed == 0 {
                self.accumulated = 0.0;
                break;
            }
            period = 1.0 / self.speed as f64;
        }
        self.stalled = 0.0;
        self.stall = None;
    }

    /// One frame of a replay (`docs/06`, The driver): a seek on its way
    /// moves first, and otherwise the playback steps a tick at a time at
    /// the viewer's pace. A paused replay stays paused, whatever its log
    /// holds, and one that is done runs no further.
    fn play(&mut self, dt: f64) {
        let Engine::Replay(viewer) = &mut self.engine else {
            return;
        };
        self.snapshots.since += dt;
        if let Some(target) = self.seeking {
            let started = std::time::Instant::now();
            let mut there = viewer.seek_some(target, SEEK_CHUNK);
            while !there && started.elapsed() < SEEK_FRAME {
                there = viewer.seek_some(target, SEEK_CHUNK);
            }
            if there {
                self.seeking = None;
            }
            self.tick = viewer.tick();
            self.own_hashes.clear();
            self.own_hashes.insert(self.tick, viewer.state_hash());
            // A jump, not a step: there is nothing to interpolate from.
            self.snapshots = Snapshots {
                prev: None,
                cur: viewer.snapshot(),
                since: 0.0,
            };
            self.last_report = StepReport::default();
            self.accumulated = 0.0;
            return;
        }
        if self.speed == 0 {
            return;
        }
        self.accumulated += dt;
        let period = 1.0 / self.speed as f64;
        let mut ran = 0u32;
        while self.accumulated >= period && ran < 64 {
            let Engine::Replay(viewer) = &mut self.engine else {
                return;
            };
            let Some(report) = viewer.advance(self.debug.watches()) else {
                self.accumulated = 0.0;
                break;
            };
            let hits = report.hits.clone();
            self.last_report = report;
            self.tick = viewer.tick();
            self.own_hashes.clear();
            self.own_hashes.insert(self.tick, viewer.state_hash());
            let prev = std::mem::replace(&mut self.snapshots.cur, viewer.snapshot());
            self.snapshots.prev = Some(prev);
            self.snapshots.since = 0.0;
            self.accumulated -= period;
            ran += 1;
            // A hit pauses the playback here: it leaves no time to spend.
            self.after_tick(hits);
        }
    }

    /// Wait a frame on the sets for the ticks through `through`, the last
    /// tick this frame would have run: the next one, or, paused, the one
    /// that carries the command. Past the threshold the report names the
    /// lowest of those ticks a peer's set is missing for, and those peers.
    fn stall(&mut self, dt: f64, through: u64) {
        self.stalled += dt;
        let threshold = if self.speed == 0 {
            self.stall_report_ticks as f64
        } else {
            self.stall_report_ticks as f64 / self.speed as f64
        };
        if self.stalled >= threshold {
            let next = self.tick.saturating_add(1);
            let (tick, awaited) = (next..=through)
                .map(|t| (t, self.log_missing(t)))
                .find(|(_, awaited)| !awaited.is_empty())
                .unwrap_or((next, Vec::new()));
            self.stall = Some(Stall {
                tick,
                awaited,
                waited: self.stalled,
            });
        }
    }

    /// The peers awaited before `tick` can run: those whose set for it is
    /// missing, and for the first tick those whose opening set (tick 0) is,
    /// as `ready` has it.
    fn log_missing(&self, tick: u64) -> Vec<TeamId> {
        let mut missing = self.log.missing_for(tick);
        if tick == 1 {
            missing.extend(self.log.missing_for(0));
            missing.sort();
            missing.dedup();
        }
        missing
    }

    /// The match so far as a replay (Q36): the map's bytes, every command
    /// in the log, and the ticks run. The headless driver reproduces this
    /// peer's hash stream from it. It records the version of this build
    /// and this peer's hash at its last tick (Q60), so a later build can
    /// say it plays the file back differently.
    pub fn replay(&self) -> replay::Replay {
        if let Some(v) = self.viewer() {
            return v.replay().clone();
        }
        let (ticks, hash) = self.replay_point();
        replay::Replay {
            map: self.map_text.clone(),
            commands: self.log.commands().cloned().collect(),
            ticks,
            version: Some(replay::GAME_VERSION.to_string()),
            final_hash: Some(hash),
            team: Some(self.player),
        }
    }

    /// The tick the replay runs to and this peer's hash there, which name
    /// its file (Q36): the last tick run — or, on a desync over a hash,
    /// the tick the peers disagree on, though the driver may have run past
    /// it before the other's hash arrived (Q38).
    pub fn replay_point(&self) -> (u64, u64) {
        match &self.desync {
            Some(Desync {
                tick,
                own: Some(own),
                ..
            }) => (*tick, *own),
            _ => (self.tick, self.state_hash()),
        }
    }

    /// Whether the player may place `plan` on `at` now (Q49): paint and
    /// overlay only on ground the team has seen. A read; nothing is written.
    /// Never on a replay, which takes no mark.
    pub fn may_plan(&self, at: sim::TilePos, plan: sim::PlanKind) -> Result<(), String> {
        match &self.engine {
            Engine::Match(sim) => sim.world.may_plan(self.player, at, plan),
            Engine::Replay(_) => Err("a replay sends no command".into()),
        }
    }

    /// The last completed-tick snapshot.
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshots.cur
    }

    /// What the player's team knows of a tile's ground, as the sim last
    /// reported it (Q65): its height and whether it is ground, or `None`
    /// for a tile it has not seen, which a ground tool leaves alone.
    pub fn known_ground(&self, at: sim::TilePos) -> Option<crate::marks::Known> {
        let (min, max) = self.bounds;
        if !(min.x..=max.x).contains(&at.x) || !(min.y..=max.y).contains(&at.y) {
            return None;
        }
        let team = self.snapshot().teams.iter().find(|t| t.id == self.player)?;
        // A team's tiles come in row-then-column order from the
        // south-west, so the tile's place is known; the search is for a
        // snapshot that ever comes otherwise.
        let width = (max.x - min.x + 1) as usize;
        let idx = (at.y - min.y) as usize * width + (at.x - min.x) as usize;
        let mem = match team.tiles.get(idx) {
            Some((p, mem)) if *p == at => mem,
            _ => team.tiles.iter().find(|(p, _)| *p == at).map(|(_, m)| m)?,
        };
        (mem.state != sim::world::TileState::Unknown).then(|| crate::marks::Known {
            height: mem.height.level(),
            ground: mem.terrain == sim::map::Terrain::Ground,
        })
    }

    /// What marking each of `tiles` with the armed ground tool submits
    /// (`docs/07`, Marks), given the team's plans and what it knows of
    /// each tile: `tool` is the tool's name, or `None` for the row's
    /// clear, and `began` the tile the stroke began on, whose height
    /// *level* asks of every tile.
    pub fn ground_commands(
        &self,
        tool: Option<&str>,
        tiles: &[sim::TilePos],
        began: Option<sim::TilePos>,
        max: u8,
    ) -> Vec<CommandKind> {
        let held: std::collections::BTreeMap<sim::TilePos, &sim::world::Plans> = self
            .snapshot()
            .teams
            .iter()
            .find(|t| t.id == self.player)
            .map(|t| t.plans.iter().map(|(p, x)| (*p, x)).collect())
            .unwrap_or_default();
        let stroke = crate::marks::Stroke {
            anchor: began.and_then(|p| self.known_ground(p)).map(|k| k.height),
            max,
        };
        tiles
            .iter()
            .filter_map(|p| {
                let known = self.known_ground(*p);
                crate::marks::ground_command(tool, *p, known, held.get(p).copied(), stroke)
            })
            // A deposit's, a spring's and a sink's ground does not change.
            .filter(|c| match c {
                CommandKind::Mark { at, plan, .. } => self.may_plan(*at, *plan).is_ok(),
                _ => true,
            })
            .collect()
    }

    /// The tiles carrying the player's team's own wire, as the sim last
    /// reported them (Q62).
    pub fn wired(&self) -> std::collections::BTreeSet<sim::TilePos> {
        self.snapshot()
            .teams
            .iter()
            .find(|t| t.id == self.player)
            .map(|t| t.wires.iter().map(|(p, _)| *p).collect())
            .unwrap_or_default()
    }

    /// The tiles carrying the player's team's own pipe, as the sim last
    /// reported them (Q67).
    pub fn piped(&self) -> std::collections::BTreeSet<sim::TilePos> {
        self.snapshot()
            .teams
            .iter()
            .find(|t| t.id == self.player)
            .map(|t| t.pipes.iter().map(|(p, _)| *p).collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::bundle_of;

    fn driver() -> Driver {
        let map = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/maps/first.toml"
        ))
        .unwrap();
        let fool = std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/opposition/fool"
        ));
        Driver::new(
            &map,
            &[&fool],
            vec![CommandKind::Deploy {
                deployment: "printer".into(),
                bundle: bundle_of("while True:\n    wait(5)\n"),
            }],
        )
        .unwrap()
    }

    #[test]
    fn the_map_sets_the_starting_speed_and_ticks_follow_the_clock() {
        let mut d = driver();
        assert_eq!(d.speed, 10);
        d.advance(0.05);
        assert_eq!(d.tick, 0, "half a tick period: no tick yet");
        d.advance(0.05);
        assert_eq!(d.tick, 1);
        d.advance(1.0);
        assert_eq!(d.tick, 11);
        assert!(d.snapshots.prev.is_some());
        assert_eq!(d.snapshots.cur.tick, 11);
        assert!(d.stall.is_none());
    }

    #[test]
    fn a_submitted_command_is_agreed_delay_ticks_later_and_the_paused_driver_reaches_it() {
        let mut d = driver();
        d.advance(0.5);
        assert_eq!(d.tick, 5);
        let agreed = d.submit(CommandKind::SetSpeed(0)).unwrap();
        assert_eq!(agreed, 8, "tick + delay");
        d.advance(1.0);
        assert_eq!(d.speed, 0, "the SetSpeed landed on its tick");
        assert_eq!(
            d.tick, 8,
            "the frame ran on past the tick the pause landed on"
        );
        // Paused: nothing runs until a command is in the log, then exactly
        // the ticks up to it.
        d.advance(5.0);
        assert_eq!(d.tick, 8);
        let agreed = d.submit(CommandKind::SetSpeed(20)).unwrap();
        assert_eq!(agreed, 11);
        d.advance(0.001);
        assert_eq!(d.tick, 11, "ran up to the command's tick without the clock");
        assert_eq!(d.speed, 20);
        // The pause kept none of the second it landed in: the first tick
        // after it is a whole period away.
        d.advance(0.04);
        assert_eq!(d.tick, 11, "the time the pause cut short ran later");
        d.advance(0.5);
        assert_eq!(d.tick, 21);
    }

    #[test]
    fn a_paused_driver_stops_short_of_a_scripted_teams_next_command() {
        // A script with an entry after the pause: a depot plan at tick 0,
        // as the Fool's, and another at tick 30. No deploys, so no bundles.
        let dir = std::env::temp_dir().join(format!("pg2-late-script-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mark = |tick: u64, x: i32, y: i32| {
            format!(
                "[[command]]\ntick = {tick}\nkind = \"Mark\"\nat = [{x}, {y}]\nplan = \"building\"\nvalue = \"depot\"\n"
            )
        };
        let script = format!("name = \"late\"\n{}{}", mark(0, 1, 0), mark(30, 1, 1));
        std::fs::write(dir.join("script.toml"), script).unwrap();
        let map = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/maps/first.toml"
        ))
        .unwrap();
        let mut d = Driver::new(
            &map,
            &[&dir],
            vec![CommandKind::Deploy {
                deployment: "printer".into(),
                bundle: bundle_of("while True:\n    wait(5)\n"),
            }],
        )
        .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            d.log
                .commands()
                .any(|c| c.tick == 30 && c.sender == TeamId(1)),
            "the script's late entry is in the log from the start"
        );
        d.advance(0.5);
        d.submit(CommandKind::SetSpeed(0)).unwrap();
        d.advance(1.0);
        assert_eq!((d.speed, d.tick), (0, 8));
        // Paused: the script's tick-30 entry is in the log, and the driver
        // does not run to it (P6).
        d.advance(5.0);
        assert_eq!(d.tick, 8, "ran on to a scripted team's command");
        // A player's command: the driver runs exactly to its tick.
        let agreed = d.submit(CommandKind::SetSpeed(20)).unwrap();
        assert_eq!(agreed, 11);
        d.advance(0.001);
        assert_eq!(
            d.tick, 11,
            "stopped at the player's command, not the script's"
        );
    }

    #[test]
    fn a_missing_peer_set_stalls_and_is_reported_after_the_threshold() {
        let mut d = driver();
        // A third peer nobody submits for: the driver waits.
        d.log = {
            let mut log = CommandLog::new([TeamId(0), TeamId(1), TeamId(7)]);
            for c in d.log.commands() {
                log.push(c.clone());
            }
            log
        };
        d.advance(1.0);
        assert_eq!(d.tick, 0, "a tick ran without every peer's set");
        assert!(d.stall.is_none(), "reported too early");
        for _ in 0..30 {
            d.advance(0.11);
        }
        let stall = d
            .stall
            .clone()
            .expect("a stall report after stall_report_ticks");
        assert_eq!(stall.tick, 1);
        assert_eq!(stall.awaited, vec![TeamId(7)]);
        assert_eq!(stall.peers(), "team 7");
        assert!(stall.waited >= 3.0, "waited {}", stall.waited);
        // The sets arrive: the ticks run (a bounded burst per frame, so the
        // stalled seconds catch up) and the report clears.
        for t in 0..=100 {
            d.log.submit_set(TeamId(7), t, vec![]);
        }
        d.advance(0.1);
        assert!(d.tick >= 30, "tick {}", d.tick);
        assert!(d.stall.is_none());
    }

    #[test]
    fn a_resign_during_a_stall_lands_on_the_tick_it_was_told() {
        let mut d = driver();
        d.log = {
            let mut log = CommandLog::new([TeamId(0), TeamId(1), TeamId(7)]);
            for c in d.log.commands() {
                log.push(c.clone());
            }
            log
        };
        for _ in 0..40 {
            d.advance(0.11);
        }
        let stall = d.stall.clone().expect("stalled");
        let lands = d.next_open_tick();
        assert!(lands > stall.tick, "{lands}");
        assert_eq!(d.submit(CommandKind::Resign).unwrap(), lands);
        for t in 0..=100 {
            d.log.submit_set(TeamId(7), t, vec![]);
        }
        d.advance(1.0);
        assert!(d.stall.is_none());
        assert_eq!(d.tick, lands, "the match ended on the resign's tick");
        assert_eq!(d.ended, Some(Some(TeamId(1))), "the Fool stands alone");
    }

    #[test]
    fn a_paused_stall_reports_the_lowest_tick_a_set_is_missing_for() {
        // Paused, A submits: it waits on team 1's set for every tick up to
        // the command's, and team 1 sends them one at a time.
        let (mut a, mut end) = paused_against_the_test();
        let next = a.tick + 1;
        let agreed = a.submit(CommandKind::SetSpeed(0)).unwrap();
        assert!(agreed >= next + 2, "a run of fewer than three ticks");
        assert!(
            (next + 1..=agreed).all(|t| !a.log.has_set(TeamId(1), t)),
            "team 1's set for a tick past the next is in hand already"
        );
        let mut team_1_sends = |tick: u64| {
            end.send(&Message::Set {
                sender: TeamId(1),
                tick,
                commands: vec![],
            });
        };
        // The next tick's sets are in hand, team 1's perhaps since before
        // the pause, and the one after's are not.
        if !a.log.has_set(TeamId(1), next) {
            team_1_sends(next);
        }
        a.advance(1.0);
        assert!(a.desync.is_none(), "{:?}", a.desync);
        assert_eq!(a.tick + 1, next, "A ran without team 1's sets");
        assert!(a.stall.is_none(), "reported too early");
        for _ in 0..a.stall_report_ticks {
            a.advance(1.0);
        }
        let stall = a
            .stall
            .clone()
            .expect("a stall report after stall_report_ticks");
        assert_eq!(stall.tick, next + 1, "not the tick whose set is missing");
        assert_eq!(stall.awaited, vec![TeamId(1)]);
        assert_eq!(stall.peers(), "team 1");
        assert!(
            stall.waited >= a.stall_report_ticks as f64,
            "waited {}",
            stall.waited
        );
        // That set arrives, and the report moves on to the next one missing.
        team_1_sends(next + 1);
        a.advance(0.1);
        let stall = a.stall.clone().expect("still stalled");
        assert_eq!(
            (stall.tick, stall.awaited),
            (next + 2, vec![TeamId(1)]),
            "not the next tick whose set is missing"
        );
        assert_eq!(a.tick + 1, next, "A ran without team 1's sets");
        // The rest arrive: A runs to its command and the report clears.
        for tick in next + 2..=agreed {
            team_1_sends(tick);
        }
        a.advance(0.1);
        assert_eq!(a.tick, agreed, "A did not reach its command");
        assert!(a.stall.is_none());
    }

    #[test]
    fn a_running_stall_reports_the_next_tick_whatever_later_set_is_in_hand() {
        let (mut a, mut end) = against_the_test();
        for _ in 0..10 {
            a.advance(0.1);
            answer(&mut end);
        }
        // Team 1 stops answering: A runs what it has the sets for and waits.
        for _ in 0..3 {
            a.advance(0.1);
        }
        let next = a.tick + 1;
        assert!(a.stall.is_none(), "reported too early");
        // A later tick's set in hand changes nothing: running, the driver
        // waits on the next tick alone.
        end.send(&Message::Set {
            sender: TeamId(1),
            tick: next + 1,
            commands: vec![],
        });
        for _ in 0..30 {
            a.advance(0.11);
        }
        assert_eq!(a.tick + 1, next, "A ran without team 1's set");
        let stall = a
            .stall
            .clone()
            .expect("a stall report after stall_report_ticks");
        assert_eq!(stall.tick, next);
        assert_eq!(stall.awaited, vec![TeamId(1)]);
        assert!(stall.waited >= 3.0, "waited {}", stall.waited);
        // The set arrives: both ticks run and the report clears.
        end.send(&Message::Set {
            sender: TeamId(1),
            tick: next,
            commands: vec![],
        });
        a.advance(0.1);
        assert_eq!(a.tick, next + 1);
        assert!(a.stall.is_none());
    }

    #[test]
    fn a_stall_on_an_opening_set_names_the_first_tick_and_the_peer() {
        // Tick 0 is never stepped: its sets apply with tick 1's, so tick 1
        // waits on both. Team 1's set for tick 1 is in hand and its opening
        // set is not.
        let (mut a, mut end) = against_the_test();
        end.send(&Message::Set {
            sender: TeamId(1),
            tick: 1,
            commands: vec![],
        });
        for _ in 0..30 {
            a.advance(0.11);
        }
        assert_eq!(a.tick, 0, "a tick ran without team 1's opening set");
        let stall = a
            .stall
            .clone()
            .expect("a stall report after stall_report_ticks");
        assert_eq!(stall.tick, 1);
        assert_eq!(stall.awaited, vec![TeamId(1)]);
        end.send(&Message::Set {
            sender: TeamId(1),
            tick: 0,
            commands: vec![],
        });
        a.advance(0.1);
        assert_eq!(a.tick, 1);
        assert!(a.stall.is_none());
    }

    fn map_text() -> String {
        std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/maps/first.toml"
        ))
        .unwrap()
    }

    fn opening() -> Vec<CommandKind> {
        vec![CommandKind::Deploy {
            deployment: "printer".into(),
            bundle: bundle_of("while True:\n    wait(5)\n"),
        }]
    }

    /// Two peers over a loopback, the player of each the map's two teams.
    fn peers() -> (Driver, Driver) {
        let (la, lb) = net::exchange::Loopback::pair(TeamId(0), TeamId(1));
        let map = map_text();
        let a = Driver::with_exchange(&map, &[], TeamId(0), opening(), Box::new(la)).unwrap();
        let b = Driver::with_exchange(&map, &[], TeamId(1), opening(), Box::new(lb)).unwrap();
        (a, b)
    }

    #[test]
    fn two_peers_run_in_lockstep_agree_on_every_hash_and_share_a_command() {
        let (mut a, mut b) = peers();
        assert_eq!(a.remote_peers, BTreeSet::from([TeamId(1)]));
        for _ in 0..30 {
            a.advance(0.1);
            b.advance(0.1);
        }
        assert!(a.tick >= 25 && b.tick >= 25, "{} {}", a.tick, b.tick);
        assert!(a.tick.abs_diff(b.tick) <= 1, "{} {}", a.tick, b.tick);
        assert!(a.desync.is_none() && b.desync.is_none());
        assert!(a.hashes_compared >= 20 && b.hashes_compared >= 20);
        assert!(a.stall.is_none() && b.stall.is_none());
        // A's command lands on B on the agreed tick.
        let agreed = a.submit(CommandKind::SetSpeed(2)).unwrap();
        assert!(agreed > a.tick);
        for _ in 0..20 {
            a.advance(0.1);
            b.advance(0.1);
        }
        assert!(b.tick > agreed);
        assert_eq!(b.speed, 2, "B did not take A's SetSpeed");
        assert_eq!(a.speed, 2);
        assert!(a.desync.is_none() && b.desync.is_none());
    }

    #[test]
    fn a_peer_that_stops_stalls_the_other_until_it_returns() {
        let (mut a, mut b) = peers();
        for _ in 0..10 {
            a.advance(0.1);
            b.advance(0.1);
        }
        let at = a.tick;
        for _ in 0..40 {
            a.advance(0.11);
        }
        assert!(a.tick <= at + 1, "A ran on without B's sets");
        let stall = a.stall.clone().expect("a stall report");
        assert_eq!(stall.awaited, vec![TeamId(1)]);
        // A submission during the stall lands on a tick not yet sent.
        let agreed = a.submit(CommandKind::SetSpeed(5)).unwrap();
        for _ in 0..40 {
            b.advance(0.1);
            a.advance(0.1);
        }
        assert!(a.stall.is_none());
        assert!(a.tick > agreed && b.tick > agreed);
        assert_eq!(b.speed, 5);
        assert!(a.desync.is_none() && b.desync.is_none());
    }

    /// Two peers paused on one tick by a `SetSpeed(0)` of A's.
    fn paused_peers() -> (Driver, Driver) {
        let (mut a, mut b) = peers();
        for _ in 0..30 {
            a.advance(0.1);
            b.advance(0.1);
        }
        a.submit(CommandKind::SetSpeed(0)).unwrap();
        for _ in 0..40 {
            a.advance(0.1);
            b.advance(0.1);
        }
        assert_eq!((a.speed, b.speed), (0, 0), "the peers did not pause");
        assert_eq!(a.tick, b.tick, "the peers paused on different ticks");
        (a, b)
    }

    /// Both peers hold one log, each command in it once, and one world.
    fn assert_one_match(a: &Driver, b: &Driver) {
        assert!(a.desync.is_none() && b.desync.is_none());
        assert!(a.stall.is_none() && b.stall.is_none());
        assert_eq!(
            a.log.commands().collect::<Vec<_>>(),
            b.log.commands().collect::<Vec<_>>(),
            "the peers' logs differ"
        );
        assert_eq!(a.tick, b.tick);
        assert_eq!(a.state_hash(), b.state_hash());
    }

    /// Paused, the peer at `submitter` submits: both run exactly to the
    /// agreed tick (Q32), and its `SetSpeed` above zero resumes both (P15).
    fn a_paused_pair_reaches_the_command_of(submitter: usize) {
        let (a, b) = paused_peers();
        let mut pair = [a, b];
        let at = pair[0].tick;
        let compared = pair[0].hashes_compared;
        let delay = pair[0].delay;
        let agreed = pair[submitter].submit(CommandKind::SetSpeed(0)).unwrap();
        assert_eq!(agreed, at + delay, "tick + delay");
        for _ in 0..10 {
            for d in &mut pair {
                d.advance(0.1);
            }
        }
        for d in &pair {
            assert_eq!(
                d.tick, agreed,
                "team {} did not run exactly to the command's tick",
                d.player.0
            );
            assert_eq!(d.speed, 0);
            assert!(
                d.hashes_compared >= compared + delay,
                "team {} compared no hash for the ticks it ran",
                d.player.0
            );
        }
        assert_one_match(&pair[0], &pair[1]);
        // The command that ends a pause arrives the same way.
        let agreed = pair[submitter].submit(CommandKind::SetSpeed(10)).unwrap();
        for _ in 0..20 {
            for d in &mut pair {
                d.advance(0.1);
            }
        }
        for d in &pair {
            assert_eq!(d.speed, 10, "team {} did not resume", d.player.0);
            assert!(d.tick > agreed + 5, "team {}: {}", d.player.0, d.tick);
            assert!(d.desync.is_none() && d.stall.is_none());
        }
    }

    #[test]
    fn two_paused_peers_reach_the_command_the_first_submits() {
        a_paused_pair_reaches_the_command_of(0);
    }

    #[test]
    fn two_paused_peers_reach_the_command_the_second_submits() {
        a_paused_pair_reaches_the_command_of(1);
    }

    #[test]
    fn two_paused_peers_that_both_submit_reach_both_commands() {
        let (mut a, mut b) = paused_peers();
        let from_a = a.submit(CommandKind::SetSpeed(0)).unwrap();
        let from_b = b.submit(CommandKind::SetSpeed(0)).unwrap();
        let last = from_a.max(from_b);
        for _ in 0..10 {
            a.advance(0.1);
            b.advance(0.1);
        }
        assert_eq!((a.tick, b.tick), (last, last));
        for (tick, sender) in [(from_a, TeamId(0)), (from_b, TeamId(1))] {
            for d in [&a, &b] {
                let held = d
                    .log
                    .commands()
                    .filter(|c| c.tick == tick && c.sender == sender)
                    .count();
                assert_eq!(
                    held, 1,
                    "team {}'s command on team {}",
                    sender.0, d.player.0
                );
            }
        }
        assert_one_match(&a, &b);
    }

    /// P24: the tick a `SetSpeed` lands on is the last its frame runs at
    /// the old speed, and what is left of the frame goes at the new one.
    #[test]
    fn a_change_of_speed_paces_what_is_left_of_its_frame() {
        // Five ticks in, a `SetSpeed` agreed for tick 8, then one frame
        // of a little over a second: three tenths of it reach tick 8 at
        // speed 10, and the 0.72 s left is spent at the new speed.
        let after = |speed: u64| {
            let mut d = driver();
            d.advance(0.5);
            assert_eq!(d.submit(CommandKind::SetSpeed(speed)).unwrap(), 8);
            d.advance(1.02);
            assert_eq!(d.speed, speed);
            d
        };
        let mut d = after(20);
        assert_eq!(d.tick, 22, "0.72 s at twenty a second is fourteen ticks");
        d.advance(0.04);
        assert_eq!(d.tick, 23, "the 0.02 s left over was dropped");
        let mut d = after(2);
        assert_eq!(d.tick, 9, "0.72 s at two a second is one tick");
        d.advance(0.3);
        assert_eq!(d.tick, 10, "the 0.22 s left over was dropped");
    }

    /// Every driver in turn takes a frame, `rounds` times over; the frame
    /// of each is its own length, `dts` taken round and round.
    fn run(peers: &mut [Driver], dts: &[f64], rounds: usize) {
        for _ in 0..rounds {
            for (d, dt) in peers.iter_mut().zip(dts.iter().cycle()) {
                d.advance(*dt);
            }
        }
    }

    /// Every driver holds the one match the first does.
    fn assert_all_one_match(peers: &[Driver]) {
        for d in peers {
            assert_one_match(&peers[0], d);
        }
    }

    /// P24: running, the peer at `submitter` pauses the match, and every
    /// peer stops on the agreed tick, whatever the length of its frames —
    /// `dts`, a peer each — having sent no set past it.
    fn peers_pause_on_the_agreed_tick(peers: &mut [Driver], dts: &[f64], submitter: usize) {
        run(peers, dts, 12);
        let agreed = peers[submitter].submit(CommandKind::SetSpeed(0)).unwrap();
        run(peers, dts, 40);
        for d in peers.iter() {
            assert_eq!(
                (d.speed, d.tick),
                (0, agreed),
                "team {}, frames of {dts:?}, did not stop on the tick the pause landed on",
                d.player.0
            );
        }
        for d in peers.iter() {
            assert_eq!(
                d.sent_through,
                Some(agreed),
                "team {}, frames of {dts:?}, sent a set past the pause",
                d.player.0
            );
        }
        assert_all_one_match(peers);
    }

    #[test]
    fn two_peers_whose_frames_differ_pause_on_one_tick() {
        // Frames of several ticks each, so the pause lands inside one: the
        // peer whose frame ran on past it stopped a tick after the other
        // (I28).
        for dts in [[0.25, 0.35], [0.35, 0.25], [0.3, 0.2]] {
            for submitter in 0..2 {
                let (a, b) = peers();
                peers_pause_on_the_agreed_tick(&mut [a, b], &dts, submitter);
            }
        }
    }

    #[test]
    fn a_peer_with_time_left_in_the_frame_it_pauses_in_sends_no_set_past_the_pause() {
        // One peer's frames are a tick or less and the other's are longer:
        // the second waits on the first with time in hand, and once
        // stopped on the pause's tick with the first, having sent its set
        // for the tick after.
        for dts in [[0.1, 0.25], [0.25, 0.1], [0.04, 0.35], [1.0, 0.07]] {
            for submitter in 0..2 {
                let (a, b) = peers();
                peers_pause_on_the_agreed_tick(&mut [a, b], &dts, submitter);
            }
        }
    }

    /// Three teams in a row, each with a deposit to its north: 9 by 5,
    /// origin at the centre, so x in -4..=4 and y in -2..=2. The map the
    /// repo ships has two teams.
    const THREE: &str = r#"
name = "three"
speed = 10
width = 9
height = 5
ground_water = 20
terrain = """
.........
.o..o..o.
.........
.........
.........
"""
heights = """
444444444
444444444
444444444
444444444
444444444
"""
[deposit_default]
cap = 50
regrowth = 1
amount = 50
[[team]]
start = [-3, -1]
[[team]]
start = [0, -1]
[[team]]
start = [3, -1]
"#;

    /// Three peers over a mesh, the player of each one of `THREE`'s teams.
    fn three_peers() -> [Driver; 3] {
        let ends =
            net::exchange::Loopback::mesh([(TeamId(0), &[]), (TeamId(1), &[]), (TeamId(2), &[])]);
        ends.map(|end| {
            let me = end.me();
            Driver::with_exchange(THREE, &[], me, opening(), Box::new(end)).unwrap()
        })
    }

    #[test]
    fn three_peers_whose_frames_differ_pause_on_one_tick() {
        for submitter in 0..3 {
            let mut peers = three_peers();
            assert_eq!(
                peers[0].remote_peers,
                BTreeSet::from([TeamId(1), TeamId(2)])
            );
            peers_pause_on_the_agreed_tick(&mut peers, &[0.25, 0.35, 0.3], submitter);
        }
    }

    /// Paused on one tick, the peer at `submitter` submits: every driver
    /// runs exactly to the agreed tick (Q32) and holds one match there,
    /// and its `SetSpeed` above zero resumes them all (P15).
    fn the_paused_reach_the_command_of(peers: &mut [Driver], submitter: usize) {
        let at = peers[0].tick;
        let delay = peers[0].delay;
        // A driver compares one hash a tick from each of the others.
        let others = peers.len() as u64 - 1;
        let compared: Vec<u64> = peers.iter().map(|d| d.hashes_compared).collect();
        for d in peers.iter() {
            assert_eq!((d.speed, d.tick), (0, at), "team {}", d.player.0);
        }
        let agreed = peers[submitter].submit(CommandKind::SetSpeed(0)).unwrap();
        assert_eq!(agreed, at + delay, "tick + delay");
        run(peers, &[0.1], 10);
        for (d, compared) in peers.iter().zip(compared) {
            assert_eq!(
                d.tick, agreed,
                "team {} did not run exactly to the command's tick",
                d.player.0
            );
            assert_eq!(d.speed, 0);
            assert_eq!(
                d.hashes_compared,
                compared + delay * others,
                "team {} did not compare every peer's hash for the ticks it ran",
                d.player.0
            );
        }
        assert_all_one_match(peers);
        // The command that ends a pause arrives the same way.
        let agreed = peers[submitter].submit(CommandKind::SetSpeed(10)).unwrap();
        run(peers, &[0.1], 20);
        for d in peers.iter() {
            assert_eq!(d.speed, 10, "team {} did not resume", d.player.0);
            assert!(d.tick > agreed + 5, "team {}: {}", d.player.0, d.tick);
            assert!(d.desync.is_none() && d.stall.is_none());
        }
    }

    /// I29: three peers paused on one tick by a `SetSpeed(0)` of the
    /// last's, then the one at `submitter` submits.
    fn three_paused_peers_reach_the_command_of(submitter: usize) {
        let mut peers = three_peers();
        run(&mut peers, &[0.1], 30);
        peers[2].submit(CommandKind::SetSpeed(0)).unwrap();
        run(&mut peers, &[0.1], 40);
        the_paused_reach_the_command_of(&mut peers, submitter);
    }

    #[test]
    fn three_paused_peers_reach_the_command_the_first_submits() {
        three_paused_peers_reach_the_command_of(0);
    }

    #[test]
    fn three_paused_peers_reach_the_command_the_second_submits() {
        three_paused_peers_reach_the_command_of(1);
    }

    #[test]
    fn three_paused_peers_reach_the_command_the_third_submits() {
        three_paused_peers_reach_the_command_of(2);
    }

    /// I29: a host with a scripted team beside it, and a joiner, paused;
    /// the one at `submitter` submits. The host is team 0 of `THREE`, the
    /// script team 1 and the joiner team 2. The script has an entry on a
    /// tick between the pause and the command, which the host, who loaded
    /// the script, does not run to, and the joiner, who is sent it as any
    /// peer's set, does: they meet on the command's tick all the same.
    fn a_paused_host_with_a_script_and_a_joiner_reach_the_command_of(submitter: usize) {
        let delay = Data::load().unwrap().net.delay;
        // Paused by a command sent before the first tick, the match stops
        // on tick `delay`, and a command sent then is for twice that.
        let late = delay + 1;
        assert!(
            late < delay * 2,
            "no tick between the pause and the command"
        );
        let dir = std::env::temp_dir().join(format!(
            "pg2-host-script-{submitter}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mark = |tick: u64, x: i32, y: i32| {
            format!(
                "[[command]]\ntick = {tick}\nkind = \"Mark\"\nat = [{x}, {y}]\nplan = \"building\"\nvalue = \"depot\"\n"
            )
        };
        let script = format!("name = \"late\"\n{}{}", mark(0, 1, 0), mark(late, 1, 1));
        std::fs::write(dir.join("script.toml"), script).unwrap();
        let [host_end, joiner_end] =
            net::exchange::Loopback::mesh([(TeamId(0), &[TeamId(1)]), (TeamId(2), &[])]);
        let host = Driver::with_exchange(THREE, &[&dir], TeamId(0), opening(), Box::new(host_end))
            .unwrap();
        let joiner =
            Driver::with_exchange(THREE, &[], TeamId(2), opening(), Box::new(joiner_end)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(host.remote_peers, BTreeSet::from([TeamId(2)]));
        assert_eq!(joiner.remote_peers, BTreeSet::from([TeamId(0), TeamId(1)]));
        let mut peers = [host, joiner];
        let scripted = |d: &Driver| {
            d.log
                .commands()
                .any(|c| c.tick == late && c.sender == TeamId(1))
        };
        assert_eq!(peers[1].submit(CommandKind::SetSpeed(0)).unwrap(), delay);
        run(&mut peers, &[0.1], 20);
        // Paused, neither runs to the script's entry: the host knows it for
        // a script's, and the joiner has not been sent it.
        for d in &peers {
            assert_eq!((d.speed, d.tick), (0, delay), "team {}", d.player.0);
        }
        assert!(scripted(&peers[0]) && !scripted(&peers[1]));
        the_paused_reach_the_command_of(&mut peers, submitter);
        assert!(
            scripted(&peers[1]),
            "the joiner never took the script's entry"
        );
    }

    #[test]
    fn a_paused_host_with_a_script_and_a_joiner_reach_the_command_the_host_submits() {
        a_paused_host_with_a_script_and_a_joiner_reach_the_command_of(0);
    }

    #[test]
    fn a_paused_host_with_a_script_and_a_joiner_reach_the_command_the_joiner_submits() {
        a_paused_host_with_a_script_and_a_joiner_reach_the_command_of(1);
    }

    /// A driver against a hand-driven end: the test plays team 1.
    fn against_the_test() -> (Driver, net::exchange::Loopback) {
        let (la, lb) = net::exchange::Loopback::pair(TeamId(0), TeamId(1));
        let a =
            Driver::with_exchange(&map_text(), &[], TeamId(0), opening(), Box::new(la)).unwrap();
        (a, lb)
    }

    /// Answer every set A sends with an empty set of team 1's, and return
    /// A's hashes.
    fn answer(end: &mut net::exchange::Loopback) -> Vec<(u64, u64)> {
        let mut hashes = Vec::new();
        for e in end.poll() {
            match e {
                Event::Message(Message::Set { tick, .. }) => end.send(&Message::Set {
                    sender: TeamId(1),
                    tick,
                    commands: vec![],
                }),
                Event::Message(Message::Hash { tick, hash, .. }) => hashes.push((tick, hash)),
                _ => {}
            }
        }
        hashes
    }

    #[test]
    fn a_peer_hashing_a_tick_differently_is_a_desync_that_stops_the_driver() {
        let (mut a, mut end) = against_the_test();
        let mut sent = false;
        for _ in 0..40 {
            a.advance(0.1);
            for (tick, hash) in answer(&mut end) {
                if tick == 3 && !sent {
                    sent = true;
                    end.send(&Message::Hash {
                        sender: TeamId(1),
                        tick,
                        hash: hash ^ 1,
                    });
                }
            }
        }
        let desync = a.desync.clone().expect("a desync report");
        assert_eq!(desync.tick, 3);
        assert!(desync.report.contains("desync at tick 3"), "{desync:?}");
        // The replay stops at the tick the peers disagree on and reproduces
        // this peer's hash there, whatever the driver ran past it (Q38).
        let own = desync.own.expect("a hash desync carries this peer's hash");
        assert_eq!(a.replay_point(), (3, own));
        let replay = a.replay();
        assert_eq!(replay.ticks, 3);
        assert_eq!(replay.run().last().copied(), Some(own));
        assert!(
            a.tick < 10,
            "the driver ran on after the desync: {}",
            a.tick
        );
        assert!(a.events.iter().any(|e| e.contains("desync")));
    }

    #[test]
    fn a_wrong_hash_in_hand_stops_a_frame_of_several_ticks_on_that_tick() {
        // Team 1's set for every tick a frame of a second could run, and
        // with `wrong` its hash for tick 3, in hand before A runs a tick.
        let frame = |wrong: Option<u64>| {
            let (mut a, mut end) = against_the_test();
            for tick in 0..=20 {
                end.send(&Message::Set {
                    sender: TeamId(1),
                    tick,
                    commands: vec![],
                });
            }
            if let Some(hash) = wrong {
                end.send(&Message::Hash {
                    sender: TeamId(1),
                    tick: 3,
                    hash,
                });
            }
            a.advance(1.0);
            let hashes = answer(&mut end);
            (a, end, hashes)
        };
        let (agreeing, _end, hashes) = frame(None);
        assert_eq!(agreeing.tick, 10, "a second at speed 10 is ten ticks");
        let own = hashes
            .iter()
            .find(|(tick, _)| *tick == 3)
            .expect("A's hash for tick 3")
            .1;
        let (mut a, _end, hashes) = frame(Some(own ^ 1));
        let desync = a.desync.clone().expect("a desync report");
        assert_eq!((desync.tick, desync.own), (3, Some(own)));
        assert_eq!(a.tick, 3, "the frame ran on after the desync");
        assert_eq!(hashes.last(), Some(&(3, own)), "a hash past the desync");
        a.advance(1.0);
        assert_eq!(a.tick, 3);
    }

    /// A paused on its own `SetSpeed(0)`, every set it sent answered.
    fn paused_against_the_test() -> (Driver, net::exchange::Loopback) {
        let (mut a, mut end) = against_the_test();
        a.submit(CommandKind::SetSpeed(0)).unwrap();
        for _ in 0..20 {
            a.advance(0.1);
            answer(&mut end);
        }
        assert_eq!(a.speed, 0, "A did not pause");
        (a, end)
    }

    #[test]
    fn a_wrong_hash_in_hand_stops_a_paused_run_to_a_command_on_that_tick() {
        // Paused, A submits and is answered, so one frame would run every
        // tick up to the command's; with `wrong`, team 1's hash for the
        // first of them is in hand before it does.
        let frame = |wrong: Option<u64>| {
            let (mut a, mut end) = paused_against_the_test();
            let first = a.tick + 1;
            let agreed = a.submit(CommandKind::SetSpeed(0)).unwrap();
            assert!(agreed > first, "one tick is no run of several");
            a.advance(0.1);
            answer(&mut end);
            assert_eq!(a.tick + 1, first, "A ran without team 1's sets");
            if let Some(hash) = wrong {
                end.send(&Message::Hash {
                    sender: TeamId(1),
                    tick: first,
                    hash,
                });
            }
            a.advance(0.1);
            let hashes = answer(&mut end);
            (a, end, first, agreed, hashes)
        };
        let (agreeing, _end, first, agreed, hashes) = frame(None);
        assert_eq!(agreeing.tick, agreed, "A did not reach its command");
        let own = hashes
            .iter()
            .find(|(tick, _)| *tick == first)
            .expect("A's hash for the first tick")
            .1;
        let (mut a, _end, first, _, hashes) = frame(Some(own ^ 1));
        let desync = a.desync.clone().expect("a desync report");
        assert_eq!((desync.tick, desync.own), (first, Some(own)));
        assert_eq!(a.tick, first, "the paused run went on after the desync");
        assert_eq!(hashes.last(), Some(&(first, own)), "a hash past the desync");
        a.advance(0.1);
        assert_eq!(a.tick, first);
    }

    #[test]
    fn a_set_sent_ahead_is_not_sent_again_when_a_peers_earlier_command_arrives() {
        let (mut a, mut end) = paused_against_the_test();
        let agreed = a.submit(CommandKind::SetSpeed(0)).unwrap();
        a.advance(0.1);
        // A's sets are out through its command's tick. Team 1's own
        // command is for the first of those ticks, earlier than A's.
        let mut sent: Vec<u64> = Vec::new();
        for e in end.poll() {
            if let Event::Message(Message::Set { tick, .. }) = e {
                sent.push(tick);
            }
        }
        let first = *sent.first().expect("A sent no set");
        assert_eq!(sent.last(), Some(&agreed), "A's sets stop short: {sent:?}");
        assert!(first < agreed, "{sent:?}");
        for tick in sent {
            let commands = if tick == first {
                vec![Command::new(tick, TeamId(1), 0, CommandKind::SetSpeed(0))]
            } else {
                vec![]
            };
            end.send(&Message::Set {
                sender: TeamId(1),
                tick,
                commands,
            });
        }
        a.advance(0.1);
        assert_eq!(a.tick, first, "A did not stop on team 1's command");
        a.advance(0.1);
        assert_eq!(a.tick, agreed, "A did not go on to its own");
        let again: Vec<u64> = end
            .poll()
            .into_iter()
            .filter_map(|e| match e {
                Event::Message(Message::Set { tick, .. }) => Some(tick),
                _ => None,
            })
            .collect();
        assert_eq!(again, Vec::<u64>::new(), "A sent a set a second time");
        assert_eq!(a.next_open_tick(), agreed + a.delay);
        assert!(a.desync.is_none());
    }

    #[test]
    fn a_set_this_peer_refuses_is_a_desync_and_a_lost_peer_is_no_longer_awaited() {
        let (mut a, mut end) = against_the_test();
        end.send(&Message::Set {
            sender: TeamId(1),
            tick: 0,
            commands: vec![Command::new(0, TeamId(1), 0, CommandKind::SetSpeed(99))],
        });
        a.advance(0.1);
        assert!(
            a.desync
                .as_ref()
                .is_some_and(|d| d.report.contains("refuses") && d.own.is_none()),
            "{:?}",
            a.desync
        );

        let (mut a, mut end) = against_the_test();
        for _ in 0..5 {
            a.advance(0.1);
            answer(&mut end);
        }
        let at = a.tick;
        drop(end);
        for _ in 0..10 {
            a.advance(0.1);
        }
        assert!(
            a.tick > at + 5,
            "A stalled on a peer that is gone: {}",
            a.tick
        );
        assert!(a.remote_peers.is_empty());
        assert!(
            a.events.iter().any(|e| e.contains("team 1 left")),
            "{:?}",
            a.events
        );
        assert!(a.desync.is_none());
    }

    /// P18: a sender's set for a tick is taken once. A second is a desync
    /// naming the sender and the tick, and nothing of it enters the log,
    /// so the replay saved holds what the peers applied and no more.
    #[test]
    fn a_second_set_for_a_tick_is_refused_and_the_replay_is_as_it_was() {
        let (mut a, mut end) = against_the_test();
        for _ in 0..5 {
            a.advance(0.1);
            answer(&mut end);
        }
        // Team 1's set for a tick A has neither run nor been answered for.
        let ahead = a.tick + 5;
        let first = Command::new(ahead, TeamId(1), 0, CommandKind::SetSpeed(2));
        end.send(&Message::Set {
            sender: TeamId(1),
            tick: ahead,
            commands: vec![first.clone()],
        });
        a.advance(0.0);
        assert!(a.desync.is_none(), "{:?}", a.desync);
        assert_eq!(a.log.sets_for(ahead), vec![first.clone()]);
        let before = a.replay();

        end.send(&Message::Set {
            sender: TeamId(1),
            tick: ahead,
            commands: vec![Command::new(ahead, TeamId(1), 0, CommandKind::SetSpeed(5))],
        });
        a.advance(0.0);
        let desync = a.desync.clone().expect("a second set is a desync");
        assert_eq!((desync.tick, desync.own), (ahead, None));
        assert!(
            desync.report.contains("team 1")
                && desync.report.contains(&format!("tick {ahead}"))
                && desync.report.contains("already in hand"),
            "{desync:?}"
        );
        assert!(a.events.contains(&desync.report), "{:?}", a.events);
        assert_eq!(a.log.sets_for(ahead), vec![first]);
        assert_eq!(a.replay().commands, before.commands);
    }

    /// P18: a set for a tick this peer has already run is refused the same
    /// way — the last tick run, and tick 0 once tick 1 has run, since tick
    /// 0 is never stepped and its set applied with tick 1's.
    #[test]
    fn a_set_for_a_tick_already_run_is_refused_and_the_replay_is_as_it_was() {
        for opening in [false, true] {
            let (mut a, mut end) = against_the_test();
            for _ in 0..5 {
                a.advance(0.1);
                answer(&mut end);
            }
            // Team 1's opening set, empty, was taken with tick 0 unrun.
            assert!(a.tick >= 3 && a.desync.is_none(), "{:?}", a.desync);
            let ran = if opening { 0 } else { a.tick };
            let before = a.replay();
            end.send(&Message::Set {
                sender: TeamId(1),
                tick: ran,
                commands: vec![Command::new(ran, TeamId(1), 0, CommandKind::SetSpeed(2))],
            });
            a.advance(0.0);
            let desync = a.desync.clone().expect("a set for a tick run is a desync");
            assert_eq!((desync.tick, desync.own), (ran, None));
            assert!(
                desync.report.contains("team 1")
                    && desync.report.contains(&format!("tick {ran}"))
                    && desync.report.contains("already run"),
                "{desync:?}"
            );
            assert!(a.events.contains(&desync.report), "{:?}", a.events);
            assert_eq!(a.replay().commands, before.commands);
        }
    }

    /// A driver some ticks into a match with the test, every set it was
    /// answered with taken, and its hash for a tick it has run.
    fn settled_against_the_test() -> (Driver, net::exchange::Loopback, (u64, u64)) {
        let (mut a, mut end) = against_the_test();
        let mut hashes = Vec::new();
        for _ in 0..5 {
            a.advance(0.1);
            hashes.extend(answer(&mut end));
        }
        a.advance(0.0);
        assert!(a.tick >= 3 && a.desync.is_none(), "{:?}", a.desync);
        let ran = *hashes.first().expect("A's hash for a tick");
        (a, end, ran)
    }

    /// What team 1 says that A takes for a desync: over a hash, a tick A
    /// ran hashed differently; otherwise a set for a tick A has run.
    fn disagreement(a: &Driver, over_a_hash: bool, ran: (u64, u64)) -> Message {
        if over_a_hash {
            Message::Hash {
                sender: TeamId(1),
                tick: ran.0,
                hash: ran.1 ^ 1,
            }
        } else {
            Message::Set {
                sender: TeamId(1),
                tick: a.tick,
                commands: vec![],
            }
        }
    }

    /// P22: a desync stops the match, so a set that arrives after one is
    /// applied by nobody. It is dropped — whichever way the desync was
    /// found, and whether the set is behind it in one frame's batch or
    /// comes in a later frame — and the log and the replay saved from it
    /// are as they stood at the desync.
    #[test]
    fn a_set_sent_after_a_desync_leaves_the_log_and_the_replay_as_they_stood() {
        for (over_a_hash, same_frame) in
            [(true, false), (true, true), (false, false), (false, true)]
        {
            let case = format!("over a hash: {over_a_hash}, in the same frame: {same_frame}");
            let (mut a, mut end, ran) = settled_against_the_test();
            // A tick A has not run and holds no set of team 1's for.
            let ahead = a.tick + 5;
            assert!(!a.log.has_set(TeamId(1), ahead), "{case}");
            let log = a.log.clone();
            let commands = a.replay().commands;

            end.send(&disagreement(&a, over_a_hash, ran));
            let at_the_desync = (!same_frame).then(|| {
                a.advance(0.0);
                assert!(a.desync.is_some(), "{case}");
                a.replay()
            });
            end.send(&Message::Set {
                sender: TeamId(1),
                tick: ahead,
                commands: vec![Command::new(ahead, TeamId(1), 0, CommandKind::SetSpeed(2))],
            });
            a.advance(0.0);
            let desync = a.desync.clone().expect("a desync report");
            assert_eq!(a.log, log, "{case}");
            assert_eq!(a.replay().commands, commands, "{case}");
            if let Some(replay) = at_the_desync {
                assert_eq!(a.replay(), replay, "{case}");
            }
            // And the frames after change nothing more.
            let replay = a.replay();
            a.advance(0.1);
            assert_eq!(a.log, log, "{case}");
            assert_eq!(a.replay(), replay, "{case}");
            assert_eq!(a.desync, Some(desync), "{case}");
        }
    }

    /// P22: what a stopped driver still takes. A peer that leaves is still
    /// seen to leave, in the frame of the desync and after it, so the
    /// screen does not go on naming a peer that is gone; and the first
    /// report stands, whatever hash arrives later.
    #[test]
    fn a_peer_that_leaves_after_a_desync_is_seen_to_leave_and_the_report_stands() {
        for same_frame in [false, true] {
            let (mut a, mut end, ran) = settled_against_the_test();
            end.send(&disagreement(&a, false, ran));
            if !same_frame {
                a.advance(0.0);
                assert!(a.desync.is_some());
            }
            end.send(&disagreement(&a, true, ran));
            end.send(&Message::Bye { sender: TeamId(1) });
            a.advance(0.0);
            let desync = a.desync.clone().expect("a desync report");
            assert_eq!((desync.tick, desync.own), (a.tick, None), "{desync:?}");
            assert!(a.remote_peers.is_empty(), "in the same frame: {same_frame}");
            assert!(
                a.events.iter().any(|e| e.contains("team 1 left")),
                "{:?}",
                a.events
            );
        }
    }

    #[test]
    fn a_map_with_no_team_for_a_peer_cannot_be_hosted() {
        let map = map_text();
        let fool = std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/opposition/fool"
        ));
        assert_eq!(Driver::remote_teams(&map, 0).unwrap(), vec![TeamId(1)]);
        assert!(Driver::remote_teams(&map, 1).unwrap().is_empty());
        let e = match Driver::host(&map, &[&fool], opening(), "127.0.0.1:0", |_| {}) {
            Err(e) => e,
            Ok(_) => panic!("hosted a map with no seat for a peer"),
        };
        assert!(e.contains("no team left"), "{e}");
        // A peer seated nowhere is refused before the match starts.
        let (la, _lb) = net::exchange::Loopback::pair(TeamId(0), TeamId(5));
        let e = match Driver::with_exchange(&map, &[], TeamId(0), opening(), Box::new(la)) {
            Err(e) => e,
            Ok(_) => panic!("seated team 1 nowhere and started anyway"),
        };
        assert!(e.contains("no peer for team(s) 1"), "{e}");
    }

    #[test]
    fn the_replay_of_a_match_reproduces_its_hash() {
        let mut d = driver();
        d.advance(1.0);
        let agreed = d.submit(CommandKind::SetSpeed(20)).unwrap();
        d.advance(1.0);
        assert!(d.tick > agreed, "ran past the command's tick: {}", d.tick);
        let replay = d.replay();
        assert_eq!(replay.ticks, d.tick);
        let back = replay::Replay::from_ron(&replay.to_ron()).unwrap();
        let hashes = back.run();
        assert_eq!(hashes.len() as u64, d.tick);
        assert_eq!(hashes.last().copied(), Some(d.state_hash()));
        // It records this build's version and the hash it ended on (Q60),
        // so opening it here warns of nothing and its playback agrees.
        assert_eq!(back.version.as_deref(), Some(replay::GAME_VERSION));
        assert_eq!(back.final_hash, Some(d.state_hash()));
        assert_eq!(back.version_warning(), None);
        assert_eq!(back.final_hash_report(d.state_hash()), None);
    }

    #[test]
    fn an_invalid_command_is_refused_at_submission() {
        let mut d = driver();
        assert!(d.submit(CommandKind::SetSpeed(7)).is_err());
        assert!(
            d.submit(CommandKind::Mark {
                at: sim::TilePos::new(99, 0),
                plan: sim::PlanKind::Paint,
                value: None
            })
            .is_err()
        );
        assert!(d.submitted.is_empty());
    }

    fn tuning() -> Debugging {
        Debugging {
            debug_checkpoint_ticks: 5,
            debug_checkpoints_kept: 4,
            debug_step_max_ticks: 100,
            debug_hits_kept: 5,
        }
    }

    /// A match with a faster stretch and a pause in its log, as the replay
    /// it saves and the hash at the end of each of its ticks.
    fn recorded() -> (replay::Replay, Vec<u64>) {
        let mut d = driver();
        d.advance(1.0);
        d.submit(CommandKind::SetSpeed(20)).unwrap();
        d.advance(1.0);
        d.submit(CommandKind::SetSpeed(0)).unwrap();
        d.advance(1.0);
        assert_eq!(d.speed, 0, "the match paused");
        d.submit(CommandKind::SetSpeed(10)).unwrap();
        // Paused, the frame runs to the command without the clock and
        // spends none of its time; the next runs on at the speed resumed.
        d.advance(2.0);
        d.advance(1.0);
        assert!(d.tick > 40, "{}", d.tick);
        let replay = d.replay();
        assert_eq!(replay.team, Some(d.player), "the saver's team is in it");
        let hashes = replay.run();
        assert_eq!(hashes.last().copied(), Some(d.state_hash()));
        (replay, hashes)
    }

    #[test]
    fn a_replay_plays_at_the_viewers_pace_to_the_matchs_hash_and_stops() {
        let (replay, hashes) = recorded();
        let ticks = replay.ticks;
        let mut r = Driver::open_replay(replay.clone(), tuning()).unwrap();
        assert!(r.is_replay());
        assert_eq!((r.tick, r.speed, r.player), (0, 10, TeamId(0)));
        assert_eq!(r.snapshot().tick, 0);
        for hash in &hashes {
            r.advance(0.1);
            assert_eq!(r.state_hash(), *hash, "tick {}", r.tick);
            assert_eq!(r.snapshot().tick, r.tick);
            // The match's SetSpeeds are in the log and set nothing here.
            assert_eq!(r.speed, 10, "tick {}", r.tick);
        }
        assert_eq!(r.tick, ticks);
        r.advance(5.0);
        assert_eq!(r.tick, ticks, "nothing past the last tick");
        // A replay finishing ends nothing: no end screen, no file saved.
        assert_eq!(r.ended, None);
        assert_eq!(r.outcome(), None, "the match was still running");
        assert!(r.stall.is_none() && r.desync.is_none());
        // It hands back the file it was opened from.
        assert_eq!(r.replay(), replay);
    }

    #[test]
    fn a_replays_pace_and_pause_are_the_viewers() {
        let (replay, hashes) = recorded();
        let mut r = Driver::open_replay(replay, tuning()).unwrap();
        r.set_pace(0).unwrap();
        r.advance(60.0);
        assert_eq!(r.tick, 0, "paused, whatever the log holds");
        r.set_pace(20).unwrap();
        r.advance(0.5);
        assert_eq!(r.tick, 10);
        r.set_pace(0).unwrap();
        // Paused across the tick the match's own SetSpeed(20) landed on.
        r.advance(60.0);
        assert_eq!(r.tick, 10);
        r.set_pace(10).unwrap();
        r.advance(1.0);
        assert_eq!(r.tick, 20, "a tenth of a second a tick, not the match's 20");
        assert_eq!(r.state_hash(), hashes[19]);

        // A match's speed is a command's, and a match does not seek.
        let mut d = driver();
        assert!(d.set_pace(0).is_err());
        assert!(d.seek(3).is_err());
        assert_eq!((d.speed, d.seeking), (10, None));
    }

    #[test]
    fn a_replay_sends_no_command() {
        let (replay, _) = recorded();
        let mut r = Driver::open_replay(replay, tuning()).unwrap();
        r.advance(1.0);
        for kind in [CommandKind::SetSpeed(0), CommandKind::Resign] {
            let error = r.submit(kind).expect_err("a replay took a command");
            assert!(error.contains("a replay sends no command"), "{error}");
        }
        assert!(r.submitted.is_empty());
        assert_eq!(r.log.commands().count(), 0);
        let error = r
            .may_plan(sim::TilePos::new(0, 0), sim::PlanKind::Paint)
            .expect_err("a replay offered a mark");
        assert!(error.contains("a replay sends no command"), "{error}");
        let before = (r.tick, r.speed);
        r.advance(1.0);
        assert_eq!((r.tick, r.speed), (before.0 + 10, before.1));
    }

    #[test]
    fn a_seek_moves_the_playback_over_frames_and_keeps_the_pace() {
        let (replay, hashes) = recorded();
        let ticks = replay.ticks;
        let mut r = Driver::open_replay(replay, tuning()).unwrap();
        let seek = |r: &mut Driver, tick: u64| {
            r.seek(tick).unwrap();
            let mut frames = 0;
            while r.seeking.is_some() {
                // No time passes: a seek is not the clock's.
                r.advance(0.0);
                frames += 1;
                assert!(frames < 10_000, "the seek never arrived");
            }
        };
        r.advance(0.25);
        assert!(r.snapshots.prev.is_some(), "two ticks played");
        seek(&mut r, 37);
        assert_eq!(r.tick, 37);
        assert_eq!(r.state_hash(), hashes[36]);
        assert_eq!(r.snapshot().tick, 37);
        assert!(r.snapshots.prev.is_none(), "a jump has nothing to blend");
        // Back, while paused: it lands and stays paused.
        r.set_pace(0).unwrap();
        seek(&mut r, 4);
        assert_eq!((r.tick, r.speed), (4, 0));
        assert_eq!(r.state_hash(), hashes[3]);
        r.advance(10.0);
        assert_eq!(r.tick, 4);
        // Past the end is the last tick, and playing on from a seek works.
        seek(&mut r, ticks + 500);
        assert_eq!(r.tick, ticks);
        assert_eq!(r.state_hash(), *hashes.last().unwrap());
        seek(&mut r, 9);
        r.set_pace(10).unwrap();
        r.advance(0.1);
        assert_eq!(r.tick, 10);
        assert_eq!(r.state_hash(), hashes[9]);
        assert!(r.snapshots.prev.is_some());
    }

    #[test]
    fn a_replay_of_a_finished_match_reports_its_outcome_without_ending() {
        let mut d = driver();
        d.advance(1.0);
        let lands = d.submit(CommandKind::Resign).unwrap();
        d.advance(1.0);
        assert_eq!(d.tick, lands);
        assert_eq!(d.ended, Some(Some(TeamId(1))));
        let mut r = Driver::open_replay(d.replay(), tuning()).unwrap();
        r.advance(1.0);
        assert_eq!(r.outcome(), None, "not yet");
        r.advance(10.0);
        assert_eq!(r.tick, lands);
        assert_eq!(r.outcome(), Some(Some(TeamId(1))));
        assert_eq!(r.ended, None, "the end screen is the match's");
        assert_eq!(r.state_hash(), d.state_hash());
    }

    #[test]
    fn a_replay_whose_map_or_team_does_not_load_is_an_error() {
        let (replay, _) = recorded();
        let broken = replay::Replay {
            map: "not a map".into(),
            ..replay.clone()
        };
        let error = Driver::open_replay(broken, tuning()).err().expect("opened");
        assert!(error.contains("the replay's map does not load"), "{error}");
        let stranger = replay::Replay {
            team: Some(TeamId(9)),
            ..replay
        };
        let error = Driver::open_replay(stranger, tuning())
            .err()
            .expect("opened");
        assert!(error.contains("no such team"), "{error}");
    }
}
