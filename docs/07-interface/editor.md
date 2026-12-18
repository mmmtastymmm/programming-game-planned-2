*Part of [07-interface](../07-interface.md).*

# Programs and the editor

The team's **tree** is the renderer's (Q41): the programs directory as
text, edited in place. A deployment's **running version** is the sim's
(`02`): the bundle the deployment slot holds, identified by its hash (Q13).
The two meet only through `Deploy`.

- **The tree** holds `robots/` — `bot.py`, `printer.py`, `depot.py`,
  `solar.py`, `charger.py`, one per deployment (Q42, Q62) — and
  `interrupts/` with `on_fault.py`, `on_dying.py` and `on_low_power.py`
  (Q62); both folders, every deployment's file
  and all three interrupt files always exist and cannot be renamed, moved or
  deleted, and the player cannot add a file to either folder. Everything
  outside them is the player's: files and folders they add, rename, move
  and delete, shared by every robot. A file's name is `[a-z_][a-z0-9_]*.py`
  (`01`) and its stem is unique among the files outside `robots/`, since
  folders are organisational only and the language has no packages; a
  collision is a load error shown in the tree. A robot file is its bundle's
  `main.py`, never a module, so `lib/printer.py` beside `robots/printer.py`
  is no collision. A file found in `robots/` for no deployment —
  `robots/1.py` from a tree written before Q42 — composes nothing, is
  marked as an error in the tree and its window, and the player may delete
  it; the match starts without it. A file that calls a builtin Q42 removed
  — `print` or `convert` — without defining, importing or assigning that
  name itself is marked the same way at that line, since such a call loads
  but faults every time it runs.
- **Composition.** Deployment `d`'s bundle is `robots/d.py` as `main.py`,
  plus every interrupt file and every player file by its bare name. A hook
  binds from `robots/d.py` if it defines one, else from the interrupt file
  (`01`, Q41).
- **Deploying** a file sends one `Deploy` per deployment whose bundle it
  reaches — a robot file its own, a shared or interrupt file every
  deployment's — each agreed `delay` ticks later (Q12). A file shows as
  *ahead* until the sim reports every reached deployment's new hash in the
  snapshot; machines take it at their next boundary by the swap rule
  (Q11), so bots on the old version are expected for a while and the
  inspector says which version each runs.
- **The opening set** (Q9) is composed from the tree at start, one bundle
  per deployment with a non-empty robot file, and becomes the opening
  `Deploy`s; a deployment whose file is empty gets none and runs the empty
  program (`06`). The cards (`04`) use the same layout; a script's `bundle
  = "bot"` names the deployment whose bundle its tree composes.
- **Export** writes the tree back to the programs directory, on the
  player's request, and never on its own: the directory is the player's
  editor-independent store, and what they wrote there is not overwritten
  by a match they lost.
- **A bundle that fails to load** (`01`) is refused at submission, as every
  command is (`06`), and the error is shown at the file and line in its
  window and marked in the tree; nothing enters the log.
- **Hovers** (Q57). The pointer resting on a name in a file window shows
  a box: the signature as its source writes it, annotations included
  (`01`, Q56), highlighted as code; the docstring, cleaned as Python's
  `inspect.cleandoc` cleans one; and where the name is defined, a file
  and line or the kind of builtin. A name resolves as the language
  resolves it, from what the tree holds now: a `def` or `class` of the
  file, an imported name followed to the file that defines it, a module's
  own name (its docstring), `module.name`, `self.method` inside a class
  and `Class.method`, through single inheritance, and only then a game or
  language builtin or an exception class, whose text is in
  [data/language/docs.toml](../../data/language/docs.toml) — every builtin
  has an entry there, checked against the language and the cost table,
  and a game builtin's entry is held to the generated lists (`06`,
  Testing). A name the file assigns at its top level hides the builtin
  it shares a name with. An attribute of anything but a plain name —
  `me().pos` — and
  a name that resolves to nothing show no box: a guess is worse than
  silence. A file that stops parsing while it is typed keeps its last
  outline, so its hovers go on working. Hovers read only the tree, never
  the match, and change nothing a peer sees.
- **Going to a definition** (Q58). A box for a name defined in a file
  ends in a link to that file and line, and the box stays open while the
  pointer travels from the name into it, so the link can be reached; a
  command-click on the name (`Ctrl` off macOS) goes there without the
  box. Going there opens the file's window — expanded and in front if it
  was already open — scrolls the line into view, briefly lights it, and
  puts the cursor at its start. A builtin's box has no link: its text is
  in `docs.toml`, not in the tree.
- **Type underlines** (Q61). The editor checks every file of the tree
  that parses against the annotations it and the files it imports carry
  (`01`, Q56) and the signatures in `docs.toml`, and underlines in red,
  with the reason in the hover box above anything else the box shows:
  - a call to a `def`, a class or a method with too many or too few
    arguments, a keyword with no parameter, or one given twice; and a
    game builtin's call with the wrong number of arguments or any
    keyword, which the host refuses (`see`, `hear` and `me` ignore
    extra arguments, so those pass);
  - an argument, a returned value, an annotated name's value or a
    parameter's default that its annotation rules out;
  - an operator or comparison the language has for none of the types
    either side may hold, such as `"a" + 1` or `None < 2`;
  - an annotation naming something that is no type, with the spelling
    the language uses where Python's `typing` would have supplied one
    (`Optional[int]` is `int | None`).

  It underlines only what is certain. A value's type is known from a
  literal, an annotation, a call to an annotated `def` or a builtin, an
  operator on known types, or every assignment to an unannotated name
  joined; anything else, an attribute such as `me().pos` included, is
  unknown and fits everything. A union fits if any member does, a `num`
  may be an `int`, and a `bool` is a `num`. The check reads only the
  tree, changes nothing a peer sees, and never stops a deploy: a program
  it underlines runs as it would have.
- Highlighting, line numbers, the cursor's line and column, completion
  and the editor's keys are the build's choices and not rules; they
  change nothing a peer sees.

## The starter tree's files

What `data/starter`, the default programs directory, holds (Q53): a
program for each model that runs one, the three interrupt files, and
the library. This list is written by the code, from the folder:

<!-- generated:starter-files from data/starter: UPDATE_SPEC=1 cargo test -p sim --test spec_tables -->
| File of the starter tree |
|---|
| `robots/bot.py` |
| `robots/charger.py` |
| `robots/depot.py` |
| `robots/incinerator.py` |
| `robots/printer.py` |
| `robots/pump.py` |
| `robots/purifier.py` |
| `robots/solar.py` |
| `robots/spout.py` |
| `robots/tank.py` |
| `interrupts/on_dying.py` |
| `interrupts/on_fault.py` |
| `interrupts/on_low_power.py` |
| `lib/act.py` |
| `lib/geo.py` |
| `lib/jobs.py` |
| `lib/nav.py` |
| `lib/sense.py` |
| `lib/share.py` |
<!-- /generated:starter-files -->
