//! The lists a doc carries that the code already knows, written into the
//! doc by the code. A list kept by hand in a doc goes stale on the next
//! ruling that adds to it; a list this file writes cannot, since the test
//! fails until it is regenerated:
//!
//!     UPDATE_SPEC=1 cargo test -p sim --test spec_tables
//!
//! Three kinds of mark in a doc, each an HTML comment on a line of its own:
//!
//! - `<!-- generated:NAME … -->` to `<!-- /generated:NAME -->`: a list this
//!   file writes. Nothing between the marks is edited by hand.
//! - `<!-- rows:NAME -->` to `<!-- /rows:NAME -->`: a table kept by hand,
//!   prose a person writes, that must have a row for each item of a list
//!   and no other. The test reads only its first column.
//! - Everywhere else a doc would name the items, it links to the generated
//!   list instead, and there is nothing to check.
//!
//! What is generated is what the code decides and nothing it only tunes: a
//! list says which models there are and which of them run a program, not
//! how much a store holds. A number is data's, and changing one must not
//! fail a doc.

use sim::command::PlanKind;
use sim::world::{MachineRecord, Model};
use sim::{Data, Map, Sim, TeamId, TilePos};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const REGENERATE: &str = "UPDATE_SPEC=1 cargo test -p sim --test spec_tables";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The text between a region's two marks, and what stands before and
/// after it, the marks kept with those. Every `at`th region of the name.
fn region<'a>(text: &'a str, kind: &str, name: &str, path: &str) -> (&'a str, &'a str, &'a str) {
    let open = format!("<!-- {kind}:{name}");
    let close = format!("<!-- /{kind}:{name} -->");
    let start = text
        .find(&open)
        .unwrap_or_else(|| panic!("{path} has no `{open} … -->` mark"));
    let body = text[start..]
        .find("-->\n")
        .map(|at| start.saturating_add(at).saturating_add(4))
        .unwrap_or_else(|| panic!("{path}: the `{open}` mark does not end its line"));
    let end = text[body..]
        .find(&close)
        .map(|at| body.saturating_add(at))
        .unwrap_or_else(|| panic!("{path} has no `{close}` mark"));
    (&text[..body], &text[body..end], &text[end..])
}

/// Bring a generated region up to `want`, or fail saying how.
fn generated(path: &str, name: &str, want: &str) {
    let text = read(path);
    let (before, has, after) = region(&text, "generated", name, path);
    if has == want {
        return;
    }
    if std::env::var_os("UPDATE_SPEC").is_some() {
        std::fs::write(root().join(path), format!("{before}{want}{after}"))
            .unwrap_or_else(|e| panic!("{path}: {e}"));
        return;
    }
    panic!(
        "{path}: the generated `{name}` list is not what the code says.\n\
         Regenerate it: {REGENERATE}\n\
         --- in the doc ---\n{has}--- from the code ---\n{want}"
    );
}

/// What the first cell of each row of the table in a `rows` region
/// names: each thing in backticks there, a call's name without its
/// arguments, since a row may be of two that go together. The header and
/// the rule under it are left out.
fn first_cells(path: &str, name: &str) -> Vec<String> {
    let text = read(path);
    let (_, body, _) = region(&text, "rows", name, path);
    body.lines()
        .filter(|l| l.starts_with('|'))
        .skip(2)
        .filter_map(|l| l.split('|').nth(1))
        .flat_map(|cell| {
            // The parts of a cell between backticks are the odd ones.
            let named: Vec<String> = cell
                .split('`')
                .skip(1)
                .step_by(2)
                .map(|part| part.split('(').next().unwrap_or(part).to_string())
                .collect();
            // A row that names nothing in backticks, "every other
            // building", is prose and no item's row.
            named
        })
        .collect()
}

/// A table kept by hand has a row for each item of `want` and no other,
/// each once. `tables` are the `rows` regions that together hold them.
fn rows_are(what: &str, tables: &[(&str, &str)], want: impl IntoIterator<Item = String>) {
    let want: BTreeSet<String> = want.into_iter().collect();
    let mut seen: Vec<String> = Vec::new();
    for (path, name) in tables {
        seen.extend(first_cells(path, name));
    }
    let has: BTreeSet<String> = seen.iter().cloned().collect();
    let missing: Vec<&String> = want.difference(&has).collect();
    let extra: Vec<&String> = has.difference(&want).collect();
    let twice: Vec<&String> = has
        .iter()
        .filter(|item| seen.iter().filter(|s| s == item).count() > 1)
        .collect();
    let places: Vec<String> = tables
        .iter()
        .map(|(path, name)| format!("{path} (`rows:{name}`)"))
        .collect();
    assert!(
        missing.is_empty() && extra.is_empty() && twice.is_empty(),
        "{}: the table of {what} is not a row for each the code has.\n\
         no row for: {missing:?}\na row for none there is: {extra:?}\nmore than one row: {twice:?}",
        places.join(" and "),
    );
}

fn table(header: &[&str], rows: &[Vec<String>]) -> String {
    let mut out = format!("| {} |\n", header.join(" | "));
    out.push_str(&format!("|{}\n", "---|".repeat(header.len())));
    for row in rows {
        out.push_str(&format!("| {} |\n", row.join(" | ")));
    }
    out
}

fn code(s: &str) -> String {
    format!("`{s}`")
}

// ------------------------------------------------------------- models ---

/// Every model the sim has, in its own order: what it is, the deployment
/// its machines run, whether a bot builds it, and which resources its
/// store has room for.
fn models_table() -> String {
    let data = Data::load().expect("the shipped tables load");
    let rows: Vec<Vec<String>> = Model::ALL
        .iter()
        .map(|&model| {
            let deployment = model
                .deployment()
                .map_or("none: it runs no program".to_string(), |d| {
                    format!("`\"{d}\"`")
                });
            let store = match model {
                Model::Bot => "nothing; it carries a load".to_string(),
                Model::Site => "the price of what it becomes".to_string(),
                _ => {
                    let held: Vec<String> = data
                        .machines
                        .models
                        .get(model.name())
                        .map(|md| {
                            md.store
                                .iter()
                                .filter(|(_, most)| **most > lang::Num::ZERO)
                                .map(|(kind, _)| code(kind))
                                .collect()
                        })
                        .unwrap_or_default();
                    if held.is_empty() {
                        "nothing".to_string()
                    } else {
                        held.join(", ")
                    }
                }
            };
            vec![
                code(model.name()),
                model.kind().to_string(),
                deployment,
                if model.buildable() { "yes" } else { "no" }.to_string(),
                store,
            ]
        })
        .collect();
    table(
        &[
            "Model",
            "Kind",
            "Deployment",
            "A bot builds it",
            "Its store has room for",
        ],
        &rows,
    )
}

#[test]
fn the_models_list_in_02_is_what_the_code_says() {
    generated("docs/02-machines/machine.md", "models", &models_table());
}

/// What each model is made by and does is prose, kept by hand: a row for
/// each model.
#[test]
fn the_prose_table_of_models_has_a_row_for_each() {
    rows_are(
        "models",
        &[("docs/02-machines/machine.md", "models")],
        Model::ALL.iter().map(|m| m.name().to_string()),
    );
}

/// The deployments the sim takes are the models the list says run a
/// program: the hand-kept constant and the model's own answer agree.
#[test]
fn a_teams_deployments_are_the_models_that_run_a_program() {
    let from_models: Vec<&str> = Model::ALL.iter().filter_map(|m| m.deployment()).collect();
    assert_eq!(sim::world::DEPLOYMENTS.to_vec(), from_models);
}

// --------------------------------------------------------- attributes ---

const MAP: &str = r#"
name = "roster"
speed = 10
width = 20
height = 3
terrain = """
....................
....................
o...................
"""
[deposit_default]
cap = 50
regrowth = 1
amount = 50
[[team]]
start = [-10, 1]
"#;

/// The attributes a machine of each model carries, as a program reads
/// them from its record: one machine of every model placed in a world,
/// and the fields of each one's record, in the record's own order.
fn attributes() -> Vec<(Model, Vec<String>)> {
    let data = Data::load().expect("the shipped tables load");
    let map = Map::parse(MAP, &data).expect("the roster's map parses");
    let mut sim = Sim::with_data(map, data);
    let mut out = Vec::new();
    for (model, x) in Model::ALL.into_iter().zip(-8..) {
        let id = sim.world.place(model, TeamId(0), TilePos::new(x, -1), None);
        let record = MachineRecord::of(&sim.world.machines[&id]);
        let value = sim::records::machine_record(&mut sim.world, &record);
        let lang::Value::Record(r) = value else {
            panic!("a machine's record is a record");
        };
        out.push((model, r.fields.iter().map(|(k, _)| k.clone()).collect()));
    }
    out
}

/// Every attribute there is, each once, in the order a record gives
/// them, a bot's first.
fn attribute_names(of: &[(Model, Vec<String>)]) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for (_, fields) in of {
        for f in fields {
            if !all.contains(f) {
                all.push(f.clone());
            }
        }
    }
    all
}

/// The kinds of machine as a tree, with the attributes each kind adds:
/// what every machine carries at the root, what a bot adds and what
/// every building adds below it, and under the buildings what only some
/// models add.
fn kinds_diagram() -> String {
    let of = attributes();
    let all = attribute_names(&of);
    let carried = |model: Model| -> &Vec<String> {
        &of.iter()
            .find(|(m, _)| *m == model)
            .expect("every model has a record")
            .1
    };
    let on_every = |models: &[Model]| -> Vec<String> {
        all.iter()
            .filter(|a| models.iter().all(|m| carried(*m).contains(a)))
            .cloned()
            .collect()
    };
    let buildings: Vec<Model> = Model::ALL
        .into_iter()
        .filter(|m| *m != Model::Bot)
        .collect();
    let root = on_every(&Model::ALL);
    let building: Vec<String> = on_every(&buildings)
        .into_iter()
        .filter(|a| !root.contains(a))
        .collect();
    let mut out = String::from("```mermaid\nclassDiagram\n");
    let mut class = |name: &str, fields: Vec<String>| {
        if fields.is_empty() {
            out.push_str(&format!("  class {name}\n"));
        } else {
            out.push_str(&format!("  class {name} {{\n"));
            for f in fields {
                out.push_str(&format!("    {f}\n"));
            }
            out.push_str("  }\n");
        }
    };
    class("machine", root.clone());
    class(
        "bot",
        carried(Model::Bot)
            .iter()
            .filter(|a| !root.contains(a))
            .cloned()
            .collect(),
    );
    class("building", building.clone());
    for &model in &buildings {
        let mut fields: Vec<String> = carried(model)
            .iter()
            .filter(|a| !root.contains(a) && !building.contains(a))
            .cloned()
            .collect();
        if model.deployment().is_none() {
            fields.push("runs no program".to_string());
        }
        class(model.name(), fields);
    }
    out.push_str("  machine <|-- bot\n  machine <|-- building\n");
    for model in buildings {
        out.push_str(&format!("  building <|-- {}\n", model.name()));
    }
    out.push_str("```\n");
    out
}

#[test]
fn the_diagram_of_kinds_in_02_is_what_the_code_says() {
    generated("docs/02-machines/machine.md", "kinds", &kinds_diagram());
}

/// What each attribute is and holds is prose, kept by hand: a row for
/// each attribute a record carries.
#[test]
fn the_prose_table_of_attributes_has_a_row_for_each() {
    rows_are(
        "attributes",
        &[("docs/02-machines/attributes.md", "attributes")],
        attribute_names(&attributes()),
    );
}

// ----------------------------------------------- builtins, plan kinds ---

/// What each builtin does is prose, kept by hand in two tables, the
/// senses and the actions: between them a row for each builtin.
#[test]
fn the_prose_tables_of_builtins_have_a_row_for_each() {
    rows_are(
        "game builtins",
        &[
            ("docs/02-machines/senses.md", "builtins"),
            ("docs/02-machines/actions.md", "builtins"),
        ],
        sim::host::BUILTINS.iter().map(|b| b.to_string()),
    );
}

/// Each builtin has its cycle cost and its charge cost in data, and data
/// prices nothing that is no builtin.
#[test]
fn every_builtin_is_priced_in_data_and_nothing_else_is() {
    let want: BTreeSet<String> = sim::host::BUILTINS.iter().map(|b| b.to_string()).collect();
    for (path, section) in [
        ("data/language/costs.toml", "game"),
        ("data/machines.toml", "power.cost"),
    ] {
        let parsed: toml::Table = read(path).parse().unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut at: &toml::Table = &parsed;
        for part in section.split('.') {
            at = at
                .get(part)
                .and_then(|v| v.as_table())
                .unwrap_or_else(|| panic!("{path} has no [{section}]"));
        }
        let has: BTreeSet<String> = at.keys().cloned().collect();
        assert_eq!(has, want, "{path} [{section}]: a key for each builtin");
    }
}

/// The kinds of plan, in the order the sim has them. `after` walks them
/// with no wildcard arm, so a kind that is added does not compile until
/// it is given its place.
fn plan_kinds() -> Vec<PlanKind> {
    fn after(kind: PlanKind) -> Option<PlanKind> {
        match kind {
            PlanKind::Paint => Some(PlanKind::Overlay),
            PlanKind::Overlay => Some(PlanKind::Building),
            PlanKind::Building => Some(PlanKind::Wire),
            PlanKind::Wire => Some(PlanKind::Ground),
            PlanKind::Ground => Some(PlanKind::Pipe),
            PlanKind::Pipe => None,
        }
    }
    let mut out = vec![PlanKind::Paint];
    while let Some(next) = out.last().copied().and_then(after) {
        out.push(next);
    }
    out
}

#[test]
fn the_kinds_of_plan_in_02_are_what_the_code_says() {
    let kinds = plan_kinds();
    for kind in &kinds {
        assert_eq!(PlanKind::from_name(kind.name()), Some(*kind));
    }
    let rows: Vec<Vec<String>> = kinds
        .iter()
        .map(|k| vec![format!("`\"{}\"`", k.name())])
        .collect();
    generated(
        "docs/02-machines/senses.md",
        "plan-kinds",
        &table(&["Kind of plan"], &rows),
    );
}

#[test]
fn the_resources_in_02_are_what_data_says() {
    let data = Data::load().expect("the shipped tables load");
    let rows: Vec<Vec<String>> = data
        .machines
        .kinds
        .iter()
        .map(|kind| vec![code(kind)])
        .collect();
    generated(
        "docs/02-machines/machine.md",
        "resources",
        &table(&["Resource"], &rows),
    );
}

// ------------------------------------------------- the numbered docs ---

/// The numbered docs there are: `docs/NN-name.md`, by number.
fn numbered_docs() -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(root().join("docs")).expect("docs/ is there") {
        let name = entry
            .expect("a directory entry")
            .file_name()
            .to_string_lossy()
            .to_string();
        let Some(stem) = name.strip_suffix(".md") else {
            continue;
        };
        let Some((number, _)) = stem.split_once('-') else {
            continue;
        };
        if number.len() == 2 && number.chars().all(|c| c.is_ascii_digit()) && number != "00" {
            let before = out.insert(number.to_string(), name.clone());
            assert!(
                before.is_none(),
                "docs/: two numbered docs share the number {number}: {before:?} and {name}"
            );
        }
    }
    out
}

/// The overview's table of the numbered docs has a row for each, and
/// CLAUDE.md, where a session starts, links each.
#[test]
fn every_numbered_doc_is_in_the_overviews_table_and_linked_from_claude_md() {
    let docs = numbered_docs();
    rows_are(
        "numbered docs",
        &[("docs/00-overview.md", "numbered-docs")],
        docs.keys().cloned(),
    );
    let claude = read("CLAUDE.md");
    let unlinked: Vec<&String> = docs
        .values()
        .filter(|file| !claude.contains(&format!("](docs/{file})")))
        .collect();
    assert!(
        unlinked.is_empty(),
        "CLAUDE.md links no doc for: {unlinked:?}"
    );
}

// ---------------------------------------------------------- the crates ---

/// Each workspace crate and the workspace crates it uses: in what it
/// ships, and in its tests, benches and build script alone. From every
/// dependency table a manifest may spell them in.
fn crates() -> Vec<(String, BTreeSet<String>, BTreeSet<String>)> {
    let manifest = |path: &str| -> toml::Table {
        read(path).parse().unwrap_or_else(|e| panic!("{path}: {e}"))
    };
    let workspace = manifest("Cargo.toml");
    let members: Vec<String> = workspace["workspace"]["members"]
        .as_array()
        .expect("the workspace names its members")
        .iter()
        .map(|m| m.as_str().expect("a member is a path").to_string())
        .collect();
    let names: BTreeSet<String> = members
        .iter()
        .map(|m| {
            manifest(&format!("{m}/Cargo.toml"))["package"]["name"]
                .as_str()
                .expect("a package has a name")
                .to_string()
        })
        .collect();
    // The workspace crates a dependency table names: by its key, or by
    // `package` where the key renames it.
    let named = |deps: Option<&toml::Value>| -> BTreeSet<String> {
        deps.and_then(|d| d.as_table())
            .map(|t| {
                t.iter()
                    .map(|(key, spec)| {
                        spec.get("package")
                            .and_then(|p| p.as_str())
                            .unwrap_or(key)
                            .to_string()
                    })
                    .filter(|name| names.contains(name))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    for member in &members {
        let m = manifest(&format!("{member}/Cargo.toml"));
        let name = m["package"]["name"].as_str().expect("a name").to_string();
        let mut ships = named(m.get("dependencies"));
        let mut beside = named(m.get("dev-dependencies"));
        beside.extend(named(m.get("build-dependencies")));
        // A dependency for one target alone is a dependency.
        if let Some(targets) = m.get("target").and_then(|t| t.as_table()) {
            for spec in targets.values() {
                ships.extend(named(spec.get("dependencies")));
                beside.extend(named(spec.get("dev-dependencies")));
                beside.extend(named(spec.get("build-dependencies")));
            }
        }
        let beside = beside.difference(&ships).cloned().collect();
        out.push((name, ships, beside));
    }
    out.sort();
    out
}

fn crates_section() -> String {
    let all = crates();
    let list = |set: &BTreeSet<String>| -> String {
        if set.is_empty() {
            "none".to_string()
        } else {
            set.iter().map(|c| code(c)).collect::<Vec<_>>().join(", ")
        }
    };
    let mut out = String::from("```mermaid\nflowchart LR\n");
    for (name, ships, _) in &all {
        if ships.is_empty() {
            out.push_str(&format!("  {name}\n"));
        }
        for dep in ships {
            out.push_str(&format!("  {dep} --> {name}\n"));
        }
    }
    out.push_str("```\n\n");
    let rows: Vec<Vec<String>> = all
        .iter()
        .map(|(name, ships, beside)| vec![code(name), list(ships), list(beside)])
        .collect();
    out.push_str(&table(
        &[
            "Crate",
            "Uses, of the workspace's crates",
            "Uses in its tests and build alone",
        ],
        &rows,
    ));
    out
}

#[test]
fn the_crates_and_their_arrows_in_06_are_what_the_manifests_say() {
    generated("docs/06-architecture.md", "crates", &crates_section());
    rows_are(
        "crates",
        &[("docs/06-architecture.md", "crates")],
        crates().into_iter().map(|(name, _, _)| name),
    );
}

/// `docs/06`, the arrow that does not exist: nothing the sim or the
/// language is built from, or tested with, is the renderer.
#[test]
fn no_arrow_runs_into_the_sim_or_the_language_from_the_renderer() {
    for (name, ships, beside) in crates() {
        if name == "sim" || name == "lang" {
            assert!(
                !ships.contains("render") && !beside.contains("render"),
                "{name} depends on render"
            );
        }
    }
}

// ------------------------------------------- what each model has of a system ---

/// A table of the models that have some part in a system, from data: a
/// row for each model `parts` finds a part of, a column for each part,
/// `yes` or `no`. Which models have a battery is data's to say, and a
/// doc that said it by hand stopped at the models there were when it
/// was written.
fn parts_table(
    columns: &[&str],
    parts: impl Fn(Model, &sim::data::ModelData) -> Vec<bool>,
) -> String {
    let data = Data::load().expect("the shipped tables load");
    let mut header = vec!["Model"];
    header.extend(columns);
    let mut rows = Vec::new();
    for model in Model::ALL {
        let Some(md) = data.machines.models.get(model.name()) else {
            continue;
        };
        let has = parts(model, md);
        assert_eq!(has.len(), columns.len());
        if has.iter().any(|h| *h) {
            let mut row = vec![code(model.name())];
            row.extend(
                has.iter()
                    .map(|h| if *h { "yes" } else { "no" }.to_string()),
            );
            rows.push(row);
        }
    }
    table(&header, &rows)
}

#[test]
fn the_models_with_a_part_in_power_water_and_waste_are_what_data_says() {
    let zero = lang::Num::ZERO;
    generated(
        "docs/08-power.md",
        "power-parts",
        &parts_table(
            &[
                "Has a battery",
                "Generates",
                "Drains by the tick",
                "Drains more as it prints",
                "Bots recharge from it",
            ],
            |model, md| {
                vec![
                    md.battery > zero,
                    md.generation > zero,
                    md.drain > zero,
                    md.print_drain > zero,
                    model != Model::Bot && md.recharge_rate > zero,
                ]
            },
        ),
    );
    generated(
        "docs/09-water.md",
        "water-parts",
        &parts_table(
            &[
                "Has a tank",
                "Needs water by the tick",
                "Needs more as it prints",
                "Has a well",
                "Lifts water",
                "Pours water",
            ],
            |_, md| {
                vec![
                    md.tank > 0,
                    md.water_drain > 0,
                    md.print_water > 0,
                    md.well > 0,
                    md.pump_rate > 0,
                    md.pour_rate > 0,
                ]
            },
        ),
    );
    generated(
        "docs/10-waste.md",
        "waste-parts",
        &parts_table(
            &[
                "Has a store for waste",
                "Makes waste by the tick",
                "Makes waste as it prints",
                "Strains it from water",
                "Composts",
                "Burns",
                "Makes smog",
            ],
            |_, md| {
                vec![
                    md.store.get("waste").is_some_and(|most| *most > zero),
                    md.waste_rate > zero,
                    md.print_waste > zero,
                    md.purify_rate > 0,
                    md.compost_rate > zero,
                    md.burn_rate > zero,
                    md.smog_rate > 0,
                ]
            },
        ),
    );
}

// ------------------------------------------------ the other records ---

fn fields_of(value: lang::Value) -> Vec<String> {
    let lang::Value::Record(r) = value else {
        panic!("a record");
    };
    r.fields.iter().map(|(k, _)| k.clone()).collect()
}

/// The row of a builtin in `02`'s table of senses names every field of
/// the record the builtin returns, each in backticks.
fn row_names(builtin: &str, fields: Vec<String>) {
    let path = "docs/02-machines/senses.md";
    let text = read(path);
    let opener = format!("| `{builtin}(");
    let row = text
        .lines()
        .find(|l| l.starts_with(&opener))
        .unwrap_or_else(|| panic!("{path} has no row for `{builtin}`"));
    let unnamed: Vec<&String> = fields
        .iter()
        .filter(|f| !row.contains(&format!("`{f}`")))
        .collect();
    assert!(
        unnamed.is_empty(),
        "{path}: the row for `{builtin}` does not name, in backticks, the field(s) {unnamed:?} \
         of the record it returns"
    );
}

#[test]
fn the_rows_of_tile_hear_power_and_water_name_every_field_they_return() {
    let data = Data::load().expect("the shipped tables load");
    let map = Map::parse(MAP, &data).expect("the roster's map parses");
    let mut sim = Sim::with_data(map, data);
    let per_level = sim.world.data.world.water.parts;
    // A tick, so that the team has seen the tile its printer stands on.
    sim.step(&[], &[]);
    let tile = sim::records::tile_record(&mut sim.world, TeamId(0), TilePos::new(-10, 1));
    row_names("tile", fields_of(tile));
    row_names(
        "hear",
        fields_of(sim::records::sound_record(&sim::world::Sound {
            cause: "move".to_string(),
            pos: TilePos::new(0, 0),
            loudness: 0,
            tick: 0,
        })),
    );
    row_names(
        "power",
        fields_of(sim::records::power_record(&sim::world::GridFigures {
            grid: sim::EntityId(0),
            generation: lang::Num::ZERO,
            drain: lang::Num::ZERO,
            stored: lang::Num::ZERO,
            capacity: lang::Num::ZERO,
        })),
    );
    row_names(
        "water",
        fields_of(sim::records::water_record(
            &sim::world::NetworkFigures {
                network: sim::EntityId(0),
                supply: 0,
                drain: 0,
                stored: 0,
                capacity: 0,
            },
            per_level,
        )),
    );
}

// ------------------------------------------------------ the language ---

/// The interrupts, in the order the language has them. `after` walks
/// them with no wildcard arm.
fn interrupts() -> Vec<lang::Interrupt> {
    use lang::Interrupt;
    fn after(kind: Interrupt) -> Option<Interrupt> {
        match kind {
            Interrupt::Redeploy => Some(Interrupt::LowPower),
            Interrupt::LowPower => Some(Interrupt::Fault),
            Interrupt::Fault => Some(Interrupt::Dying),
            Interrupt::Dying => Some(Interrupt::Death),
            Interrupt::Death => None,
        }
    }
    let mut out = vec![Interrupt::Redeploy];
    while let Some(next) = out.last().copied().and_then(after) {
        out.push(next);
    }
    out
}

/// Each of the two tables of interrupts, the language's and the
/// machines', has a row for each kind.
#[test]
fn the_tables_of_interrupts_have_a_row_for_each() {
    for path in [
        "docs/01-language/execution.md",
        "docs/02-machines/printing-and-health.md",
    ] {
        rows_are(
            "interrupts",
            &[(path, "interrupts")],
            interrupts().iter().map(|i| i.name().to_string()),
        );
    }
}

/// The language's builtins each have a row in its table of what they
/// cost.
#[test]
fn the_table_of_the_languages_builtins_has_a_row_for_each() {
    rows_are(
        "the language's builtins",
        &[("docs/01-language/costs.md", "lang-builtins")],
        lang::builtins::BUILTINS.iter().map(|b| b.to_string()),
    );
}

// That `01`'s cost model names every cost in data, and no other, is the
// language crate's own test (`lang::data`, T10), which was there first.

// --------------------------------------------------- the starter tree ---

/// The files of the starter tree, by folder.
fn starter_files() -> Vec<String> {
    let base = root().join("data/starter");
    let mut out = Vec::new();
    for folder in ["robots", "interrupts", "lib"] {
        let mut names: Vec<String> = std::fs::read_dir(base.join(folder))
            .unwrap_or_else(|e| panic!("data/starter/{folder}: {e}"))
            .map(|e| {
                e.expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .to_string()
            })
            .filter(|n| n.ends_with(".py"))
            .collect();
        names.sort();
        out.extend(names.into_iter().map(|n| format!("{folder}/{n}")));
    }
    out
}

#[test]
fn the_starter_trees_files_in_07_are_what_is_on_disk() {
    let rows: Vec<Vec<String>> = starter_files().iter().map(|f| vec![code(f)]).collect();
    generated(
        "docs/07-interface/editor.md",
        "starter-files",
        &table(&["File of the starter tree"], &rows),
    );
}

/// The starter tree has a program for every model that runs one, and
/// for no model that runs none.
#[test]
fn the_starter_tree_has_a_program_for_each_model_that_runs_one() {
    let want: BTreeSet<String> = Model::ALL
        .iter()
        .filter_map(|m| m.deployment())
        .map(|d| format!("robots/{d}.py"))
        .collect();
    let has: BTreeSet<String> = starter_files()
        .into_iter()
        .filter(|f| f.starts_with("robots/"))
        .collect();
    assert_eq!(
        has, want,
        "data/starter/robots: a program for each deployment"
    );
}

// --------------------------------------------------- the in-game help ---

/// The help the editor shows when the pointer rests on a builtin (Q57).
/// It is kept by hand, and it explains: the rules are the docs'.
const HELP: &str = "data/language/docs.toml";

/// The game builtins' entries in the help, `[game.*]`, by builtin: each
/// one's signature and its description, as one text.
fn help() -> BTreeMap<String, String> {
    let parsed: toml::Table = read(HELP).parse().unwrap_or_else(|e| panic!("{HELP}: {e}"));
    let game = parsed
        .get("game")
        .and_then(|v| v.as_table())
        .unwrap_or_else(|| panic!("{HELP} has no [game]"));
    let help: BTreeMap<String, String> = game
        .iter()
        .map(|(name, entry)| {
            let part = |key: &str| -> &str {
                entry
                    .get(key)
                    .and_then(|v| v.as_str())
                    .unwrap_or_else(|| panic!("{HELP} [game.{name}] has no `{key}`"))
            };
            (
                name.clone(),
                format!("{}\n{}", part("signature"), part("doc")),
            )
        })
        .collect();
    // Before anything is asked of the entries: a check that read none
    // would pass on nothing.
    let has: BTreeSet<&str> = help.keys().map(String::as_str).collect();
    let want: BTreeSet<&str> = sim::host::BUILTINS.iter().copied().collect();
    assert_eq!(has, want, "{HELP} [game]: an entry for each builtin");
    help
}

/// What a text names in double quotes, the way a program writes a
/// value: every run of lower-case letters, digits and `_` that stands
/// between two `"`. Whatever stands between two quotes and is not such
/// a word — the `, ` between two values — is none, so the words are
/// found whether or not the quotes pair up.
fn quoted(text: &str) -> BTreeSet<String> {
    let parts: Vec<&str> = text.split('"').collect();
    let between = parts.len().saturating_sub(1).max(1);
    parts
        .get(1..between)
        .unwrap_or_default()
        .iter()
        .filter(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
        .map(|p| p.to_string())
        .collect()
}

/// An entry of the help that is not held to a list yet, and the list:
/// the entry is another task's as this is written. An entry here must
/// still break the rule — once it keeps it, the test fails until its
/// line is taken out, so that none outlives its reason.
///
/// `pick` names `"ore"`, which was the one resource when it was
/// written, and `"waste"`, and not `"earth"`.
const NOT_HELD_YET: &[(&str, &str)] = &[("pick", "resources")];

/// The help lists nothing by hand that the docs have a generated list
/// of (I25): the models a bot builds, the kinds of plan, the resources.
/// An entry that names two or more items of one of those lists, in
/// double quotes, names every item of it; so does the entry of `plans`
/// whatever it names, since its argument is a kind of plan. An entry
/// that would rather not names none, and says where they are.
#[test]
fn the_help_names_every_item_of_a_generated_list_or_none() {
    let data = Data::load().expect("the shipped tables load");
    // Each list, where the docs have it, and its items as a program
    // writes them. A model no bot builds is no argument of a builtin.
    let lists: [(&str, &str, Vec<String>); 3] = [
        (
            "models a bot builds",
            "docs/02-machines/machine.md, `generated:models`",
            Model::ALL
                .iter()
                .filter(|m| m.buildable())
                .map(|m| m.name().to_string())
                .collect(),
        ),
        (
            "kinds of plan",
            "docs/02-machines/senses.md, `generated:plan-kinds`",
            plan_kinds().iter().map(|k| k.name().to_string()).collect(),
        ),
        (
            "resources",
            "docs/02-machines/machine.md, `generated:resources`",
            data.machines.kinds.clone(),
        ),
    ];
    let mut wrong: Vec<String> = Vec::new();
    let mut let_off: usize = 0;
    for (entry, text) in help() {
        let named = quoted(&text);
        for (what, place, items) in &lists {
            assert!(!items.is_empty(), "the list of {what} is read");
            let (has, lacks): (Vec<&String>, Vec<&String>) =
                items.iter().partition(|item| named.contains(*item));
            let whole = entry == "plans" && *what == "kinds of plan";
            let broken = (has.len() >= 2 || whole) && !lacks.is_empty();
            if NOT_HELD_YET.contains(&(entry.as_str(), *what)) {
                let_off = let_off.saturating_add(1);
                if !broken {
                    wrong.push(format!(
                        "[game.{entry}] keeps the rule for the {what} now: \
                         take its line out of `NOT_HELD_YET`"
                    ));
                }
                continue;
            }
            if broken {
                wrong.push(format!(
                    "[game.{entry}] names {} of the {} {what} by hand, {has:?}, \
                     and not {lacks:?} (the list: {place})",
                    has.len(),
                    items.len(),
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{HELP}: an entry of the help that names the items of a generated list \
         names every one, or names none and says where they are.\n{}",
        wrong.join("\n")
    );
    // A line of `NOT_HELD_YET` that names no entry, or no list, lets
    // nothing off and would stand for ever.
    assert_eq!(
        let_off,
        NOT_HELD_YET.len(),
        "`NOT_HELD_YET` names an entry or a list there is none of"
    );
}

/// The fields of the record each of these builtins returns, as the sim
/// makes it: `me`'s are every attribute a machine of any model carries.
fn records_returned() -> Vec<(&'static str, Vec<String>)> {
    let data = Data::load().expect("the shipped tables load");
    let map = Map::parse(MAP, &data).expect("the roster's map parses");
    let mut sim = Sim::with_data(map, data);
    let per_level = sim.world.data.world.water.parts;
    // A tick, so that the team has seen the tile its printer stands on.
    sim.step(&[], &[]);
    let tile = sim::records::tile_record(&mut sim.world, TeamId(0), TilePos::new(-10, 1));
    let sound = sim::records::sound_record(&sim::world::Sound {
        cause: "move".to_string(),
        pos: TilePos::new(0, 0),
        loudness: 0,
        tick: 0,
    });
    let power = sim::records::power_record(&sim::world::GridFigures {
        grid: sim::EntityId(0),
        generation: lang::Num::ZERO,
        drain: lang::Num::ZERO,
        stored: lang::Num::ZERO,
        capacity: lang::Num::ZERO,
    });
    let water = sim::records::water_record(
        &sim::world::NetworkFigures {
            network: sim::EntityId(0),
            supply: 0,
            drain: 0,
            stored: 0,
            capacity: 0,
        },
        per_level,
    );
    vec![
        ("me", attribute_names(&attributes())),
        ("tile", fields_of(tile)),
        ("hear", fields_of(sound)),
        ("power", fields_of(power)),
        ("water", fields_of(water)),
    ]
}

/// The help of a builtin that returns a record names every field of
/// it, each in backticks, as its row in `02` does: the attributes are a
/// generated list too, and a field the help leaves out is one a player
/// does not know to read.
#[test]
fn the_help_of_a_builtin_that_returns_a_record_names_every_field() {
    let help = help();
    let mut wrong: Vec<String> = Vec::new();
    for (builtin, fields) in records_returned() {
        assert!(!fields.is_empty(), "the record of `{builtin}` is read");
        let text = &help[builtin];
        for field in fields {
            if !text.contains(&format!("`{field}`")) {
                wrong.push(format!(
                    "[game.{builtin}] does not name, in backticks, the field `{field}` \
                     of the record `{builtin}` returns"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{HELP}:\n{}", wrong.join("\n"));
}
