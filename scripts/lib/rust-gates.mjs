// The check on the Rust gates (docs/06, Testing; T7): each determinism gate
// seeded with a defect it must catch, the way check-checks.mjs seeds the doc
// checks. Run as `node scripts/check-checks.mjs . --rust` from the Rust half
// of scripts/ci.sh, because every case here needs a cargo build.
//
// The gates under test are the ones docs/06's table names: the golden replay,
// the state hash's encoding of an effect, the language fixtures, the
// language's cross-process trace, the source scan, the forks and watches, the
// determinism battery, and the battery's cross-architecture compare. A
// mutation is a defect that once shipped or one a gate claims to catch: a
// drifted hash, two kinds of effect hashed under one tag, a transcript gone
// missing, two kinds of slice written with one word, a match that ran one
// tick, a float in the wrong crate, a watch that costs budget, an emitter that
// prints no hash line, two architectures that disagree. The suite asserts the unmutated tree passes every gate, and
// that every mutation is caught by the named gate with a message naming the
// real problem.
//
// ONE FIXTURE, RESTORED BETWEEN CASES. The doc half copies the tree per
// mutation because a copy is cheap; a Rust fixture is a cargo workspace, so
// the copy lives at a stable path under target/ (rebuilt incrementally across
// runs, and cached by CI with the rest of target/). It builds into a target
// directory OF ITS OWN, target/check-checks/target: it shared the repo's for a
// while, and cargo keyed the fixture's crates to the same unit hashes as the
// real ones, so a fixture build left the real workspace with a stale lang
// whose tests then failed to compile against the source on disk — twice, an
// hour apart, until the two were separated. Every mutation names the files it
// touches, which are backed up before and restored after — a mutation that
// touched an unlisted file would leak into the next case, so the runner also
// refuses one whose named file it cannot find.

import { spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { SKIP } from "./md-files.mjs";

/** Copy the working tree, minus what the doc walker skips (target/ among them). */
function copyTree(src, dst) {
  mkdirSync(dst, { recursive: true });
  let n = 0;
  for (const entry of readdirSync(src, { withFileTypes: true })) {
    if (SKIP.has(entry.name)) continue;
    const from = join(src, entry.name);
    const to = join(dst, entry.name);
    if (entry.isDirectory()) n += copyTree(from, to);
    else if (entry.isFile()) {
      cpSync(from, to);
      n++;
    }
  }
  return n;
}

/** Rewrite a file, failing loudly if the edit matched nothing. */
function edit(path, from, to) {
  const before = readFileSync(path, "utf8");
  const after = before.replace(from, to);
  if (after === before) {
    throw new Error(`mutation matched nothing in ${path} — the fixture drifted from the mutation`);
  }
  writeFileSync(path, after);
}

/** Flip the first hex digit of the first line of a hash fixture. */
function flipHash(path) {
  const text = readFileSync(path, "utf8");
  const c = text[0];
  const flipped = c === "0" ? "1" : "0";
  writeFileSync(path, flipped + text.slice(1));
}

export function runRustGates(repo) {
  const root = resolve(repo);
  const fixture = join(root, "target", "check-checks", "tree");
  const env = {
    ...process.env,
    CARGO_TARGET_DIR: join(root, "target", "check-checks", "target"),
    // A leaked UPDATE_GOLDEN would turn every drift into a regeneration.
    UPDATE_GOLDEN: undefined,
  };
  delete env.UPDATE_GOLDEN;

  const run = (cmd, args) => {
    const r = spawnSync(cmd, args, { cwd: fixture, env, encoding: "utf8", maxBuffer: 64 << 20 });
    return { code: r.status ?? 1, out: `${r.stdout ?? ""}${r.stderr ?? ""}` };
  };
  const cargo = (...args) => () => run("cargo", ["test", "-q", ...args]);
  const battery = (...args) => () => run(join(fixture, "scripts/determinism-battery.sh"), args);
  const hashesOut = join(fixture, "target-hashes.txt");
  const cmpA = join(fixture, "compare-a.txt");
  const cmpB = join(fixture, "compare-b.txt");

  // docs/06, Testing: one entry per gate the table names.
  const GATES = {
    "replay-golden": cargo("-p", "replay", "--test", "golden"),
    "effect-hash": cargo("-p", "sim", "--test", "effect_hash"),
    "lang-golden": cargo("-p", "lang", "--test", "golden"),
    "lang-determinism": cargo("-p", "lang", "--test", "determinism"),
    "source-scan": cargo("-p", "sim", "--test", "no_floats"),
    "spec-tables": cargo("-p", "sim", "--test", "spec_tables"),
    forks: cargo("-p", "replay", "--test", "forks"),
    battery: battery(hashesOut),
    compare: battery("compare", cmpA, cmpB),
  };

  const replayGolden = "crates/replay/tests/golden";
  const langGolden = "crates/lang/tests/golden";
  const MUTATIONS = [
    // ── the golden replay ───────────────────────────────────────────────────
    { name: "golden replay: a stored hash changed", check: "replay-golden",
      expect: "replay hash drift", files: [`${replayGolden}/showcase.hashes.txt`],
      mutate: (d) => flipHash(join(d, replayGolden, "showcase.hashes.txt")) },
    { name: "golden replay: the stored artifact and the scenario diverged", check: "replay-golden",
      expect: "the in-code scenario and the stored artifact diverged", files: [`${replayGolden}/showcase.replay.ron`],
      mutate: (d) => edit(join(d, replayGolden, "showcase.replay.ron"), /ticks: (\d+)/, (_, n) => `ticks: ${Number(n) + 1}`) },
    // A match that ran one tick hashes identically everywhere, which is what
    // the alive assertions exist to refuse (CLAUDE.md).
    { name: "golden replay: a match that ran one tick", check: "replay-golden",
      expect: "the match ended early", files: ["crates/replay/tests/golden.rs"],
      mutate: (d) => edit(join(d, "crates/replay/tests/golden.rs"), /ticks: \d+,/, "ticks: 1,") },
    // The sight cache trusts a counter the world bumps at each named site
    // (I9, T38), so a site that forgets leaves it stale. The debug build
    // the gate runs in keeps the comparison the counter replaced, and
    // says which rule was broken rather than reporting a drifted hash.
    { name: "golden replay: a move the sight cache is not told of", check: "replay-golden",
      expect: "the sight cache is stale", files: ["crates/sim/src/world.rs"],
      mutate: (d) => edit(join(d, "crates/sim/src/world.rs"), /m\.pos = to;\n\s*self\.sight_changed\(\);/, "m.pos = to;") },
    // A line of sight is drawn over the ground's heights (Q65, T44), so a
    // dig or a fill is one more site the counter must hear of. A dig lands
    // in a tick in which other bots move and bump it, which would hide the
    // one that forgot, so the debug build keeps the ground tile by tile
    // as it is told of it, and names the rule whatever else moved.
    { name: "golden replay: a change of height the sight cache is not told of", check: "replay-golden",
      expect: "the sight cache is stale: the ground changed", files: ["crates/sim/src/world.rs"],
      mutate: (d) => edit(join(d, "crates/sim/src/world.rs"), /self\.stir\(idx\);\n\s*self\.ground_changed\(idx\);/, "self.stir(idx);") },
    // The state hash tells a tile a team has never seen from an index the
    // vision pass keeps, and no longer from the team's memory (I12, T42),
    // so a pass that forgets the index hashes known tiles as unknown. The
    // debug build the gate runs in reads both, and names the rule.
    { name: "golden replay: a tile the vision pass sees and does not index", check: "replay-golden",
      expect: "fell out of step with its memory", files: ["crates/sim/src/tick.rs"],
      mutate: (d) => edit(join(d, "crates/sim/src/tick.rs"), /t\.known\[idx\] = true;\n/, "") },

    // ── an effect in the state hash (docs/06, The state hash; T63) ──────────
    // An attack and a deconstruction hold one field each, the same one, so
    // their tags are all that tells them apart. The golden replay cannot be
    // trusted to see it: it sees only the kinds its match happens to have in
    // progress, and would call it a drifted hash.
    { name: "effect hash: two kinds of effect under one tag", check: "effect-hash",
      expect: "hash alike", files: ["crates/sim/src/tick.rs"],
      mutate: (d) => edit(join(d, "crates/sim/src/tick.rs"),
        /(Effect::Attack \{ target \} => \{\n\s*h\.write_u8\()6(\);)/, (_, head, tail) => `${head}5${tail}`) },

    // ── the language fixtures ───────────────────────────────────────────────
    { name: "language fixture: a stored hash changed", check: "lang-golden",
      expect: "hash drift in `showcase` with an identical transcript", files: [`${langGolden}/showcase.hashes.txt`],
      mutate: (d) => flipHash(join(d, langGolden, "showcase.hashes.txt")) },
    { name: "language fixture: the stored transcript changed", check: "lang-golden",
      expect: "transcript drift in `showcase`", files: [`${langGolden}/showcase.transcript.txt`],
      mutate: (d) => writeFileSync(join(d, langGolden, "showcase.transcript.txt"),
        readFileSync(join(d, langGolden, "showcase.transcript.txt"), "utf8") + "seeded line\n") },
    // A cost change that moves no call or event to another tick: the
    // transcript's per-tick budget and deficit are what see it (I5, T34).
    { name: "language fixture: a cost constant changed", check: "lang-golden",
      expect: "transcript drift in `showcase`", files: ["data/language/costs.toml"],
      mutate: (d) => edit(join(d, "data/language/costs.toml"), /^statement = 1$/m, "statement = 2") },
    { name: "language fixture: a transcript gone missing", check: "lang-golden",
      expect: "no stored transcript for `interrupts`", files: [`${langGolden}/interrupts.transcript.txt`],
      mutate: (d) => unlinkSync(join(d, langGolden, "interrupts.transcript.txt")) },
    // The words a transcript writes a slice and an event with are written
    // out, not taken from `Debug` (I30, T70). No transcript holds a slice
    // that ended `Stopped`, so no stored fixture moves when it takes
    // another kind's word: only the test of the forms sees it.
    { name: "language fixture: two kinds of slice written with one word", check: "lang-golden",
      expect: "two kinds of slice are written `Held`", files: ["crates/lang/tests/common/mod.rs"],
      mutate: (d) => edit(join(d, "crates/lang/tests/common/mod.rs"), 'Slice::Stopped => "Stopped"', 'Slice::Stopped => "Held"') },

    // ── the source scan (CLAUDE.md rules 2, 3 and 4) ────────────────────────
    { name: "source scan: a float in net", check: "source-scan",
      expect: "`f64` — floats are not bit-reproducible", files: ["crates/net/src/lib.rs"],
      mutate: (d) => writeFileSync(join(d, "crates/net/src/lib.rs"),
        readFileSync(join(d, "crates/net/src/lib.rs"), "utf8") + "\npub fn seeded_defect() -> f64 {\n    0.5\n}\n") },
    { name: "source scan: a HashMap in sim", check: "source-scan",
      expect: "`HashMap` — hash iteration order is nondeterministic", files: ["crates/sim/src/lib.rs"],
      mutate: (d) => writeFileSync(join(d, "crates/sim/src/lib.rs"),
        readFileSync(join(d, "crates/sim/src/lib.rs"), "utf8") + "\npub use std::collections::HashMap as SeededDefect;\n") },
    { name: "source scan: a wall clock in lang", check: "source-scan",
      expect: "`Instant` — no wall clock in the sim", files: ["crates/lang/src/lib.rs"],
      mutate: (d) => writeFileSync(join(d, "crates/lang/src/lib.rs"),
        readFileSync(join(d, "crates/lang/src/lib.rs"), "utf8") + "\npub fn seeded_defect() -> std::time::Instant {\n    std::time::Instant::now()\n}\n") },
    // The scan strips comments, so a banned name in one is legal — and a
    // scan that flagged it would be ignored the first time it fired.
    { name: "source scan: a banned name inside a comment is legal", check: "source-scan",
      skipIfClean: true, files: ["crates/net/src/lib.rs"],
      mutate: (d) => writeFileSync(join(d, "crates/net/src/lib.rs"),
        readFileSync(join(d, "crates/net/src/lib.rs"), "utf8") + "\n// no f64 or HashMap here, and no Instant either\n") },

    // ── forks and watches (docs/06, Forks; T26) ─────────────────────────────
    // Neither defect moves the golden stream, which runs unwatched and
    // never stops: only a run compared with itself sees them.
    { name: "forks: a watched boundary charges budget", check: "forks",
      expect: "watches changed the hash stream", files: ["crates/lang/src/vm.rs"],
      mutate: (d) => edit(join(d, "crates/lang/src/vm.rs"),
        "self.passed = self.passed.wrapping_add(1);\n",
        "self.passed = self.passed.wrapping_add(1);\n                if tracer.is_some() {\n                    self.spent = self.spent.wrapping_add(1);\n                }\n") },
    { name: "forks: a resumed slice takes its deficit off again", check: "forks",
      expect: "a fork stopped and resumed at every boundary left the hash stream", files: ["crates/lang/src/vm.rs"],
      mutate: (d) => edit(join(d, "crates/lang/src/vm.rs"),
        'debug_assert!(self.stopped, "only a stopped slice is resumed");\n',
        'debug_assert!(self.stopped, "only a stopped slice is resumed");\n        self.slice_budget = self.slice_budget.saturating_sub(self.deficit);\n') },

    // ── the battery and the cross-architecture compare ──────────────────────
    { name: "battery: a drifted fixture fails before any hash is emitted", check: "battery",
      expect: "replay hash drift", files: [`${replayGolden}/showcase.hashes.txt`],
      mutate: (d) => flipHash(join(d, replayGolden, "showcase.hashes.txt")) },
    // An emitter that prints nothing would leave a file the compare step reads
    // as agreement on zero streams.
    { name: "battery: an emitter that prints no hash line", check: "battery",
      expect: "no hash line", files: ["crates/replay/tests/golden.rs"],
      mutate: (d) => edit(join(d, "crates/replay/tests/golden.rs"), /"GOLDEN_FINAL_HASH=\{:016x\}"/, '"golden final hash {:016x}"') },
    { name: "compare: the two architectures disagree on a stream", check: "compare",
      expect: "disagree on GOLDEN_FINAL_HASH", files: ["compare-b.txt"],
      mutate: () => edit(cmpB, /^GOLDEN_FINAL_HASH=(.)/m, (_, c) => `GOLDEN_FINAL_HASH=${c === "0" ? "1" : "0"}`) },
    { name: "compare: a hash file with too few streams", check: "compare",
      expect: "fewer than 3 streams", files: ["compare-b.txt"],
      mutate: () => writeFileSync(cmpB, readFileSync(cmpB, "utf8").split("\n").slice(0, 2).join("\n") + "\n") },
    { name: "compare: identical files are accepted", check: "compare",
      skipIfClean: true, expect: "agree on 3 streams", files: [],
      mutate: () => {} },
    // ── the lists the docs carry that the code knows (spec_tables.rs) ──────
    // Each defect names a thing that will be there whatever the next ruling
    // adds — the bot, `see`, doc 03, the pylon — and never the last item of
    // a list, so a new model, builtin or doc does not break the case.
    { name: "generated list: a cell of it changed by hand", check: "spec-tables",
      expect: "the generated `models` list is not what the code says", files: ["docs/02-machines/machine.md"],
      mutate: (d) => edit(join(d, "docs/02-machines/machine.md"), "| `bot` | bot |", "| `bot` | building |") },
    { name: "generated list: a model the code gives a program and the doc does not", check: "spec-tables",
      expect: "the generated `models` list is not what the code says", files: ["crates/sim/src/world.rs"],
      mutate: (d) => edit(join(d, "crates/sim/src/world.rs"), "Model::Pylon | Model::Aqueduct | Model::Landfill", "Model::Aqueduct | Model::Landfill") },
    { name: "generated list: an attribute the code no longer gives a bot", check: "spec-tables",
      expect: "the generated `kinds` list is not what the code says", files: ["crates/sim/src/records.rs"],
      mutate: (d) => edit(join(d, "crates/sim/src/records.rs"), /if let Some\(pace\) = r\.pace \{\n\s*fields\.push\(\("pace", int\(i128::from\(pace\)\)\)\);\n\s*\}/, "") },
    { name: "prose table: a builtin with no row", check: "spec-tables",
      expect: 'no row for: ["see"]', files: ["docs/02-machines/senses.md"],
      mutate: (d) => edit(join(d, "docs/02-machines/senses.md"), /^\| `see\(\)` \|.*\n/m, "") },
    { name: "prose table: a row for an attribute there is none of", check: "spec-tables",
      expect: 'a row for none there is: ["ghost"]', files: ["docs/02-machines/attributes.md"],
      mutate: (d) => edit(join(d, "docs/02-machines/attributes.md"), "| `id` |", "| `ghost` | `num` | a seeded defect |\n| `id` |") },
    { name: "prose table: a numbered doc with no row in the overview", check: "spec-tables",
      expect: 'no row for: ["03"]', files: ["docs/00-overview.md"],
      mutate: (d) => edit(join(d, "docs/00-overview.md"), /^\| `03` \|.*\n/m, "") },
    { name: "data: a builtin priced that the code does not have", check: "spec-tables",
      expect: "[power.cost]: a key for each builtin", files: ["data/machines.toml"],
      mutate: (d) => edit(join(d, "data/machines.toml"), /^\[power\.cost\]\n/m, "[power.cost]\nteleport = 0\n") },
    { name: "generated list: a part a model has in data and the doc says it has not", check: "spec-tables",
      expect: "the generated `power-parts` list is not what the code says", files: ["docs/08-power.md"],
      mutate: (d) => edit(join(d, "docs/08-power.md"), /^\| `bot` \| yes \|/m, "| `bot` | no |") },
    { name: "generated list: a file of the starter tree the doc does not list", check: "spec-tables",
      expect: "the generated `starter-files` list is not what the code says", files: ["docs/07-interface/editor.md"],
      mutate: (d) => edit(join(d, "docs/07-interface/editor.md"), /^\| `robots\/bot\.py` \|\n/m, "") },
    { name: "prose table: an interrupt with no row", check: "spec-tables",
      expect: 'no row for: ["fault"]', files: ["docs/01-language/execution.md"],
      mutate: (d) => edit(join(d, "docs/01-language/execution.md"), /^\| `fault` \|.*\n/m, "") },
    { name: "prose row: a field of a record the row of its builtin does not name", check: "spec-tables",
      expect: "the row for `hear` does not name", files: ["docs/02-machines/senses.md"],
      mutate: (d) => edit(join(d, "docs/02-machines/senses.md"), /^(\| `hear\(\)` \|.*?)`loudness`/m, "$1loudness") },
    // The in-game help (I25, T69). `paint` and the printer are the first of
    // their lists, and `loudness` a field a sound has always had.
    { name: "help: a kind of plan the entry of `plans` does not name", check: "spec-tables",
      expect: 'and not ["paint"] (the list: docs/02-machines/senses.md', files: ["data/language/docs.toml"],
      mutate: (d) => edit(join(d, "data/language/docs.toml"), '"paint", "overlay"', '"overlay"') },
    { name: "help: an entry that names two of the models by hand", check: "spec-tables",
      expect: "[game.build] names 2 of the", files: ["data/language/docs.toml"],
      mutate: (d) => edit(join(d, "data/language/docs.toml"), "Place a site for `model` on", 'Place a site for `model`, "printer" or "pylon", on') },
    { name: "help: a field of a record that its builtin's entry does not name", check: "spec-tables",
      expect: "[game.hear] does not name, in backticks, the field `loudness`", files: ["data/language/docs.toml"],
      mutate: (d) => edit(join(d, "data/language/docs.toml"), "`loudness` and `tick`", "loudness and `tick`") },
    { name: "crates: a dependency in a manifest's tests that the doc does not show", check: "spec-tables",
      expect: "the generated `crates` list is not what the code says", files: ["crates/net/Cargo.toml"],
      mutate: (d) => writeFileSync(join(d, "crates/net/Cargo.toml"),
        readFileSync(join(d, "crates/net/Cargo.toml"), "utf8") + '\n[dev-dependencies]\nlang = { path = "../lang" }\n') },
  ];

  const failures = [];

  // ── The fixture ─────────────────────────────────────────────────────────────
  rmSync(fixture, { recursive: true, force: true });
  if (copyTree(root, fixture) === 0) {
    return { failures: ["check-checks --rust: copied an empty tree — the suite would test nothing"], defects: 0, inverse: 0, gates: 0 };
  }

  // ── The tree itself must pass every gate ────────────────────────────────────
  // The battery runs before the compare so the compare's baseline is the
  // battery's own output against itself.
  for (const gate of Object.keys(GATES)) {
    if (gate === "compare") {
      if (!existsSync(hashesOut)) {
        failures.push("baseline: the battery left no hash file for the compare to read");
        continue;
      }
      cpSync(hashesOut, cmpA);
      cpSync(hashesOut, cmpB);
    }
    const { code, out } = GATES[gate]();
    if (code !== 0) {
      failures.push(
        `baseline: ${gate} rejects your working tree, before any defect was seeded.\n` +
          `  The fixture is a copy of the working tree, so ${gate} fails here for the same\n` +
          `  reason it would fail on its own.\n${out.trim().split("\n").slice(-12).join("\n")}`,
      );
    }
  }
  if (failures.length) return { failures, defects: 0, inverse: 0, gates: Object.keys(GATES).length };

  // ── Every mutation must be caught, by the right gate, with a real message ──
  for (const m of MUTATIONS) {
    if (!GATES[m.check]) {
      failures.push(`${m.name}: names gate "${m.check}", which is not in the GATES table`);
      continue;
    }
    const backups = new Map();
    let ok = true;
    for (const rel of m.files) {
      const path = join(fixture, rel);
      if (!existsSync(path)) {
        failures.push(`${m.name}: names ${rel}, which the fixture does not hold`);
        ok = false;
        break;
      }
      backups.set(path, readFileSync(path));
    }
    if (!ok) continue;
    try {
      m.mutate(fixture);
      const { code, out } = GATES[m.check]();
      const tail = () => out.trim().split("\n").filter((l) => l.trim()).slice(-6).join(" / ");
      if (m.skipIfClean) {
        if (code !== 0) failures.push(`FALSE POSITIVE from ${m.check}: ${m.name}\n  ${tail()}`);
        else if (m.expect && !out.includes(m.expect)) {
          failures.push(`WRONG REPORT from ${m.check}: ${m.name}\n  accepted, but the run does not say ${JSON.stringify(m.expect)}\n  got: ${tail()}`);
        }
      } else if (code === 0) {
        failures.push(`NOT CAUGHT by ${m.check}: ${m.name}\n  the gate passed a tree containing this defect`);
      } else if (m.expect && !out.includes(m.expect)) {
        failures.push(`WRONG MESSAGE from ${m.check}: ${m.name}\n  expected to see ${JSON.stringify(m.expect)}\n  got: ${tail()}`);
      }
    } catch (e) {
      failures.push(`${m.name}: mutation itself failed — ${e.message}`);
    } finally {
      for (const [path, bytes] of backups) writeFileSync(path, bytes);
    }
  }

  const inverse = MUTATIONS.filter((m) => m.skipIfClean).length;
  return { failures, defects: MUTATIONS.length - inverse, inverse, gates: Object.keys(GATES).length };
}
