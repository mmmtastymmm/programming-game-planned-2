//! The driver's view of the other peers (`docs/06`, The driver): it sends
//! its sets and hashes, and polls for theirs. What arrives is data for the
//! log; the exchange never touches the sim. [`Loopback`] is the ends of a
//! match joined in memory, for driving its peers in one test;
//! [`crate::tcp`] is the transport a match uses.

use crate::wire::Message;
use sim::TeamId;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

/// What the exchange hands the driver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Message(Message),
    /// The connection carrying `TeamId`'s sets is gone; nothing more will
    /// arrive from it.
    Lost(TeamId),
}

pub trait Exchange {
    /// Send to every other peer. A failure surfaces later as [`Event::Lost`]
    /// from the reader that notices the connection is gone.
    fn send(&mut self, m: &Message);
    /// Everything that arrived since the last poll, in arrival order.
    fn poll(&mut self) -> Vec<Event>;
    /// The peers this exchange carries, in team order.
    fn peers(&self) -> Vec<TeamId>;
}

/// One end of an in-memory match: what one end sends, every other polls.
pub struct Loopback {
    me: TeamId,
    /// The teams whose sets this end sends: its own, and those seated
    /// beside it, as a host's scripted teams are. They are lost with it.
    seated: Vec<TeamId>,
    /// The teams seated at the other ends, in team order.
    peers: Vec<TeamId>,
    /// The other ends.
    links: Vec<Sender<Event>>,
    rx: Receiver<Event>,
    lost: Vec<TeamId>,
}

impl Loopback {
    /// Two ends joined: the first is team `ta`'s and sees team `tb`, and
    /// the reverse.
    pub fn pair(ta: TeamId, tb: TeamId) -> (Loopback, Loopback) {
        let [a, b] = Loopback::mesh([(ta, &[]), (tb, &[])]);
        (a, b)
    }

    /// An end for each of `seats`, every one joined to every other: what
    /// one sends, each of the others polls, in the order it was sent. A
    /// seat is the end's own team and the teams whose sets it sends beside
    /// its own — a host's scripted teams — which the other ends count
    /// among their peers, as a joiner's session does.
    pub fn mesh<const N: usize>(seats: [(TeamId, &[TeamId]); N]) -> [Loopback; N] {
        let ends: [(usize, Sender<Event>, Receiver<Event>); N] = std::array::from_fn(|i| {
            let (tx, rx) = channel();
            (i, tx, rx)
        });
        let txs: Vec<Sender<Event>> = ends.iter().map(|(_, tx, _)| tx.clone()).collect();
        let seated = |i: usize| {
            let (me, beside) = seats[i];
            std::iter::once(me).chain(beside.iter().copied())
        };
        ends.map(|(i, _, rx)| {
            let others = || (0..N).filter(move |j| *j != i);
            let mut peers: Vec<TeamId> = others().flat_map(seated).collect();
            peers.sort();
            Loopback {
                me: seats[i].0,
                seated: seated(i).collect(),
                peers,
                links: others().map(|j| txs[j].clone()).collect(),
                rx,
                lost: Vec::new(),
            }
        })
    }

    pub fn me(&self) -> TeamId {
        self.me
    }
}

impl Exchange for Loopback {
    fn send(&mut self, m: &Message) {
        for l in &self.links {
            let _ = l.send(Event::Message(m.clone()));
        }
    }

    fn poll(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        loop {
            match self.rx.try_recv() {
                Ok(Event::Lost(t)) => {
                    if !self.lost.contains(&t) {
                        self.lost.push(t);
                        out.push(Event::Lost(t));
                    }
                }
                Ok(e) => out.push(e),
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
        out
    }

    fn peers(&self) -> Vec<TeamId> {
        self.peers.clone()
    }
}

/// An end dropped is its teams lost to every other end, after whatever it
/// sent: nothing more will arrive from them.
impl Drop for Loopback {
    fn drop(&mut self) {
        for l in &self.links {
            for t in &self.seated {
                let _ = l.send(Event::Lost(*t));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loopback_delivers_in_order_and_reports_the_dropped_end_once() {
        let (mut a, mut b) = Loopback::pair(TeamId(0), TeamId(1));
        a.send(&Message::Bye { sender: TeamId(0) });
        a.send(&Message::Hash {
            sender: TeamId(0),
            tick: 1,
            hash: 5,
        });
        assert_eq!(
            b.poll(),
            vec![
                Event::Message(Message::Bye { sender: TeamId(0) }),
                Event::Message(Message::Hash {
                    sender: TeamId(0),
                    tick: 1,
                    hash: 5
                }),
            ]
        );
        assert_eq!(b.poll(), vec![]);
        assert_eq!(a.me(), TeamId(0));
        drop(a);
        assert_eq!(b.poll(), vec![Event::Lost(TeamId(0))]);
        assert_eq!(b.poll(), vec![]);
        assert_eq!(b.peers(), vec![TeamId(0)]);
    }

    #[test]
    fn a_mesh_of_three_delivers_to_every_other_end_and_to_none_twice() {
        let [mut a, mut b, mut c] =
            Loopback::mesh([(TeamId(0), &[]), (TeamId(1), &[]), (TeamId(2), &[])]);
        assert_eq!((a.me(), b.me(), c.me()), (TeamId(0), TeamId(1), TeamId(2)));
        assert_eq!(a.peers(), vec![TeamId(1), TeamId(2)]);
        assert_eq!(b.peers(), vec![TeamId(0), TeamId(2)]);
        assert_eq!(c.peers(), vec![TeamId(0), TeamId(1)]);
        let hash = |sender: u32, tick: u64| Message::Hash {
            sender: TeamId(sender),
            tick,
            hash: 5,
        };
        a.send(&hash(0, 1));
        b.send(&hash(1, 1));
        a.send(&hash(0, 2));
        // What an end sends reaches each of the others once and never
        // itself, and an end hears the others in the order they sent.
        assert_eq!(
            c.poll(),
            vec![
                Event::Message(hash(0, 1)),
                Event::Message(hash(1, 1)),
                Event::Message(hash(0, 2)),
            ]
        );
        assert_eq!(
            b.poll(),
            vec![Event::Message(hash(0, 1)), Event::Message(hash(0, 2))]
        );
        assert_eq!(a.poll(), vec![Event::Message(hash(1, 1))]);
        assert_eq!((a.poll(), b.poll(), c.poll()), (vec![], vec![], vec![]));
        // One end gone is lost to each of the others, once, after what it
        // sent; the two that remain still hear each other.
        b.send(&hash(1, 2));
        drop(b);
        assert_eq!(
            a.poll(),
            vec![Event::Message(hash(1, 2)), Event::Lost(TeamId(1))]
        );
        assert_eq!(
            c.poll(),
            vec![Event::Message(hash(1, 2)), Event::Lost(TeamId(1))]
        );
        c.send(&hash(2, 3));
        assert_eq!(a.poll(), vec![Event::Message(hash(2, 3))]);
        drop(c);
        assert_eq!(a.poll(), vec![Event::Lost(TeamId(2))]);
        assert_eq!(a.poll(), vec![]);
    }

    #[test]
    fn a_mesh_seats_a_hosts_scripted_team_beside_it() {
        // The host's end sends for itself and the scripted team 1; the
        // joiner awaits both, and loses both with the host.
        let [mut host, mut joiner] = Loopback::mesh([(TeamId(0), &[TeamId(1)]), (TeamId(2), &[])]);
        assert_eq!(host.peers(), vec![TeamId(2)]);
        assert_eq!(joiner.peers(), vec![TeamId(0), TeamId(1)]);
        let set = |sender: u32| Message::Set {
            sender: TeamId(sender),
            tick: 4,
            commands: vec![],
        };
        host.send(&set(0));
        host.send(&set(1));
        joiner.send(&set(2));
        assert_eq!(
            joiner.poll(),
            vec![Event::Message(set(0)), Event::Message(set(1))]
        );
        assert_eq!(host.poll(), vec![Event::Message(set(2))]);
        drop(host);
        assert_eq!(
            joiner.poll(),
            vec![Event::Lost(TeamId(0)), Event::Lost(TeamId(1))]
        );
        assert_eq!(joiner.poll(), vec![]);
    }
}
