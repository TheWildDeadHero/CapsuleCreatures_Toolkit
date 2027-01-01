//! What the Battle page's panels refuse, ask and show beside their usual edits: the Python editor's tests of the same
//! panels, step by step.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::json::{Json, parse};
use studio_core::studio::{Answer, Input, Kind, Side, Tone};

const MOVES: &str = "effects/moves.ceffect";

fn desk(place: &Place, panel: &str) -> BattleDesk {
   BattleDesk::open(&starter_game(place), panel)
}

/// A scenario as it is now, saved or not.
fn scenario(desk: &BattleDesk, name: &str) -> Json {
   let game = desk.window.game().expect("a game is open");
   let path = game
      .folder()
      .expect("a folder")
      .join(format!("bench/{name}.json"));
   let document = game.workspace().find(&path).expect("the scenario is open");
   document.data().clone()
}

/// A source of the battle as it is now, saved or not.
fn text_of(desk: &BattleDesk, file: &str) -> String {
   let game = desk.window.game().expect("a game is open");
   let path = game.folder().expect("a folder").join("data").join(file);
   game
      .workspace()
      .find(&path)
      .expect("the file is open")
      .source_text()
}

/// Gives the game a project file with more keys.
fn project_with(place: &Place, more: &str) -> std::path::PathBuf {
   let project = starter_game(place);
   place.write(
      "reference/project.json",
      &format!(r#"{{"schema": "capsule.project/1", "battle": "data/battle.json", {more}}}"#),
   );
   project
}

/// The record's entry of a custom role.
fn role(desk: &BattleDesk, name: &str) -> Option<Json> {
   let structure = desk.structure();
   let roles = structure.get("monster_layout")?.entries("roles");
   roles
      .iter()
      .find(|role| role.text("custom") == Some(name))
      .cloned()
}

/// Says no to the question asked now, and gives what it said.
fn refuse(desk: &mut BattleDesk) -> String {
   let ask = desk.window.take_ask().expect("a question is asked");
   let said = ask
      .elements
      .first()
      .map(|text| format!("{}{}", text.label, text.value));
   desk.window.answer(&ask.id, &Answer::Cancel);
   said.unwrap_or_default()
}

#[test]
fn a_second_nursery_has_its_own_name_fee_and_place() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "nursery");
   let nurseries = |desk: &BattleDesk| -> Vec<String> {
      let choices = desk.element("which").choices;
      choices.into_iter().map(|choice| choice.key).collect()
   };
   desk.press("add");
   assert_eq!(desk.element("which").value, "nursery_2");
   desk.set("nursery.name", "farm");
   assert_eq!(nurseries(&desk), ["nursery", "farm"]);
   assert!(!desk.element("nursery.fee.value").enabled);
   desk.set("nursery.fee", "true");
   desk.set("nursery.fee.value", "100 * levels_gained + 50");
   assert!(
      desk.said("fees").contains("1 levels gained: 150"),
      "{}",
      desk.said("fees")
   );
   let before = desk.structure();
   desk.set("nursery.fee.value", "100 *");
   assert!(desk.told().is_some(), "the engine refuses it");
   assert_eq!(desk.structure(), before);
   assert_eq!(
      desk.element("nursery.fee.value").value,
      "100 * levels_gained + 50"
   );
   desk.press("up");
   assert_eq!(nurseries(&desk), ["farm", "nursery"]);
   assert_eq!(desk.element("which").value, "farm");
   assert!(!desk.element("up").enabled);
   desk.press("remove");
   assert_eq!(nurseries(&desk), ["nursery"]);
}

#[test]
fn eggs_stay_while_a_nursery_delivers_them() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "nursery");
   desk.set("has_eggs", "false");
   let told = desk.told().expect("it is refused");
   assert!(
      told.contains("delivers eggs: change its delivery first"),
      "{told}"
   );
   assert_eq!(desk.element("has_eggs").value, "true");
   let orb = desk.element("refusals").rows;
   let orb = orb.iter().find(|row| row.cells[1] == "Orb").expect("the Orb");
   desk.edit("refusals", &orb.key, 2, "true");
   assert_eq!(
      desk.entry("items", "Orb").get("allow_eggs"),
      Some(&Json::Bool(true))
   );
   desk.page().undo();
   assert!(!desk.entry("items", "Orb").has("allow_eggs"));
   desk.show("recruit");
   desk.set("allow_eggs", "true");
   let recruit = desk.structure().get("recruit").cloned().expect("a section");
   assert_eq!(recruit.get("allow_eggs"), Some(&Json::Bool(true)));
}

#[test]
fn the_record_shows_its_size_and_warns_about_saves() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(
      &project_with(&place, r#""targets": ["gba", "desktop"]"#),
      "record",
   );
   let bars = |desk: &BattleDesk| [desk.said("budget.0"), desk.said("budget.1")];
   assert!(bars(&desk)[0].contains("100 B"), "{:?}", bars(&desk));
   assert!(bars(&desk)[1].contains("256 B"), "{:?}", bars(&desk));
   assert!(!desk.has("hash.warning"));
   let rows = desk.element("table").rows;
   let level = rows.iter().find(|row| row.key == "level").expect("the level");
   assert!(level.cell_tones.contains(&(0, Tone::Faint)), "a fixed ID is gray");
   desk.set("custom.name", "ribbons");
   desk.set("custom.count", "48");
   desk.press("custom.add");
   assert_eq!(desk.element("table").value, "ribbons");
   assert!(
      desk
         .said("hash.warning")
         .contains("old saves won't load with this layout")
   );
   assert_eq!(desk.element("budget.0").kind, Kind::Problem);
   desk.page().undo();
   assert!(!desk.has("hash.warning"));
}

#[test]
fn a_custom_role_is_reshaped_in_one_step() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "record");
   desk.edit("table", "level", 3, "9");
   assert!(desk.told().is_some_and(|told| told.contains("from 1 to 8")));
   desk.set("table", "current_mp");
   desk.set("custom.name", "gender");
   desk.set("custom.width", "2");
   desk.set("custom.default", "1");
   desk.press("custom.add");
   let names: Vec<String> = desk
      .element("table")
      .rows
      .into_iter()
      .map(|row| row.key)
      .collect();
   let at = names
      .iter()
      .position(|name| name == "gender")
      .expect("it is there");
   assert_eq!(names[at - 1], "current_mp");

   // What is typed stays when the game is saved in between.
   desk.set("custom.name", "sex");
   assert!(desk.window.save());
   desk.set("custom.count", "2");
   desk.set("custom.default", "0x3");
   desk.press("custom.apply");
   let shaped = role(&desk, "sex").expect("it is renamed");
   assert_eq!(
      (shaped.integer("count"), shaped.integer("default")),
      (Some(2), Some(3))
   );
   desk.page().undo();
   let before = role(&desk, "gender").expect("the old name");
   assert_eq!(
      (before.integer("count"), before.integer("default")),
      (None, Some(1))
   );

   desk.input("table", Input::DropRow("gender".to_string(), names[0].clone()));
   assert_eq!(desk.element("table").rows[0].key, "gender");
   desk.set("table", "trait");
   desk.set("engine", "stat_awaken");
   desk.press("engine.add");
   assert!(
      desk
         .element("engine")
         .choices
         .iter()
         .all(|choice| choice.key != "stat_awaken")
   );
   desk.press("remove");
   desk.set("table", "level");
   desk.press("remove");
   assert!(
      desk
         .told()
         .is_some_and(|told| told.contains("battles need the role 'level'"))
   );
}

#[test]
fn a_role_scripts_use_is_only_changed_after_a_yes() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let project = project_with(&place, r#""scripts": "data/scripts/scripts.json""#);
   place.write(
      "data/scripts/field.cscript",
      "script s {\n    role_set(0, current_mp, 1);\n}\n",
   );
   place.write(
      "data/scripts/scripts.json",
      r#"{"schema": "capsule.scripts/1", "sources": ["field.cscript"],
          "placeholders": {"pal": {"record": "current_ep", "slot": 0}}}"#,
   );
   let mut desk = BattleDesk::open(&project, "record");
   let before = desk.structure();
   desk.set("table", "current_mp");
   desk.press("remove");
   let said = refuse(&mut desk);
   assert!(said.contains("field.cscript line 2"), "{said}");
   desk.edit("table", "current_ep", 1, "fondness");
   let said = refuse(&mut desk);
   assert!(said.contains("placeholder {pal}"), "{said}");
   assert_eq!(desk.structure(), before);
   desk.edit("table", "current_ep", 1, "fondness");
   desk.answer([]);
   assert!(role(&desk, "fondness").is_some());
}

#[test]
fn the_records_other_tabs_keep_defaults_and_try_a_transfer() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "record");
   let given = |desk: &BattleDesk| {
      let layout = desk.structure().get("monster_layout").cloned();
      layout.and_then(|layout| layout.get("transfer_defaults").cloned())
   };
   desk.edit("defaults", "hp", 1, "3");
   assert_eq!(given(&desk), parse(r#"{"hp": 3}"#).ok());
   desk.edit("defaults", "hp", 1, "three");
   assert_eq!(desk.window.status(), "Transfer defaults are whole numbers.");
   desk.edit("defaults", "hp", 1, "");
   assert_eq!(given(&desk), None);

   let value = |desk: &BattleDesk, role: &str| {
      let rows = desk.element("import.results").rows;
      rows
         .into_iter()
         .find(|row| row.key == role)
         .map(|row| row.cells[1].clone())
   };
   desk.set("import.more", "level=12 seed=0x63");
   desk.press("import.run");
   assert_eq!(value(&desk, "level").as_deref(), Some("12"));
   assert_eq!(value(&desk, "seed").as_deref(), Some("99"));
   desk.press("import.browse");
   let sender = place.file("data/battle.json");
   desk.answer([("path", &sender.to_string_lossy())]);
   assert_eq!(desk.element("import.sender").value, sender.to_string_lossy());
   desk.press("import.run");
   assert_eq!(value(&desk, "level").as_deref(), Some("12"));
   desk.set("import.more", "level");
   desk.press("import.run");
   assert!(desk.element("import.results").rows.is_empty());
   let found = desk.element("import.found").children;
   assert!(
      found
         .iter()
         .any(|part| part.label == "more roles look like seed=12345, got 'level'")
   );
}

#[test]
fn the_strictest_target_limits_the_stats() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&project_with(&place, r#""targets": ["gba", "desktop"]"#), "stats");
   let species = |desk: &BattleDesk| {
      desk.manifest().entries("species")[0]
         .list("base")
         .map(|own| own.len())
   };
   assert_eq!(species(&desk), Some(9));
   desk.set("table", "defence");
   desk.press("add");
   desk.answer([("name", "luck")]);
   assert_eq!(species(&desk), Some(10));
   desk.press("add");
   desk.answer([("name", "one_more")]);
   assert!(desk.told().is_some(), "the GBA takes ten");
   assert_eq!(desk.element("table").rows.len(), 10);
   desk.press("down");
   let names = desk.rows("table");
   assert_eq!(names.iter().position(|name| name == "luck"), Some(7));
   desk.edit("table", "attack", 0, "power");
   let stats = desk.structure().entries("stats").to_vec();
   let power = stats.iter().find(|stat| stat.text("name") == Some("power"));
   assert_eq!(
      power.and_then(|stat| stat.text("transfer")),
      Some("attack"),
      "saves still find it"
   );
}

#[test]
fn a_derived_entry_is_tried_with_typed_values() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "progression");
   desk.set("entries", "3");
   desk.set("new_role", "owner_id");
   desk.press("add");
   assert_eq!(desk.element("entries").value, "4");
   desk.set("entry.way", "derived");
   desk.set("entry.expression", "seed_lo % 7 + element");
   desk.set("entry.range", "0 9");
   desk.edit("preview.inputs", "seed_lo", 1, "20");
   desk.set("preview.element", "1");
   desk.press("preview.run");
   assert_eq!(desk.said("preview.result"), "= 7");
   let before = desk.structure();
   desk.set("entry.expression", "unknown_input + 1");
   assert!(desk.has("entry.problem") || desk.told().is_some());
   assert_eq!(desk.structure(), before);
   let entry = before.entries("generation")[4].clone();
   assert_eq!(entry.text("derived"), Some("seed_lo % 7 + element"));
   assert_eq!(entry.get("range"), Some(&Json::array([0, 9])));
}

#[test]
fn an_items_own_rate_moves_the_odds() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "recruit");
   let plain = desk.said("odds");
   desk.set("preview.rate_bonus", "60");
   assert_ne!(desk.said("odds"), plain);
   desk.set("preview.item", "Dusk Orb");
   assert_eq!(
      desk.element("preview.rate_bonus").value,
      "0",
      "an item's own rate is taken, and this one counts at run time"
   );
   desk.edit("bonuses", "Doze", 1, "much");
   let bonuses = desk.element("bonuses").rows;
   assert!(bonuses.iter().all(|row| row.cells[1] != "much"));
}

#[test]
fn a_phase_and_a_step_are_dropped_between_others() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "turn");
   assert!(desk.element("phases").drops_between);
   let phases = |desk: &BattleDesk| -> Vec<String> {
      let structure = desk.structure();
      let turn = structure.get("turn").expect("a turn");
      let runs = turn
         .entries("end_of_turn")
         .iter()
         .filter_map(|phase| phase.text("run"));
      runs.map(str::to_string).collect()
   };
   let before = phases(&desk);
   let drop = |desk: &mut BattleDesk, id: &str, from: &str, other: &str, side: Side| {
      desk.input(id, Input::DropBeside(from.to_string(), other.to_string(), side));
   };
   drop(&mut desk, "phases", "0", "1", Side::Above);
   assert_eq!(phases(&desk), before, "it is there already");
   drop(&mut desk, "phases", "0", "1", Side::Below);
   assert_eq!(phases(&desk)[..2], [before[1].clone(), before[0].clone()]);
   drop(&mut desk, "phases", "1", "0", Side::Above);
   assert_eq!(phases(&desk), before);
   desk.show("pipelines");
   assert!(desk.element("steps").drops_between);
   let steps = desk.rows("steps");
   drop(&mut desk, "steps", "0", "4", Side::Above);
   let words = |step: &str| {
      let (_, text) = step.split_once(' ').expect("a number and the step");
      // An order that does not compile has no analysed ranges.
      let own = text.split("   ->").next().unwrap_or_default();
      own.trim().to_string()
   };
   assert_eq!(words(&desk.rows("steps")[3]), words(&steps[0]));
   assert_eq!(desk.element("steps").value, "3");
}

#[test]
fn a_rules_number_goes_back_to_the_engines() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "ai");
   let rules = |desk: &BattleDesk| desk.element("rules.table").rows;
   let count = rules(&desk).len();
   desk.set("rules.next", "noise");
   desk.press("rules.add");
   assert_eq!(rules(&desk).len(), count + 1);
   let usual = desk.element("rules.number:max");
   assert!(usual.is_default);
   assert!(!desk.element("rules.default:max").enabled);
   desk.set("rules.number:max", "8");
   assert!(!desk.element("rules.number:max").is_default);
   desk.press("rules.default:max");
   assert_eq!(desk.element("rules.number:max").value, usual.value);
   desk.set("profiles", "Battler");
   desk.press("profile.remove");
   assert!(desk.told().is_some_and(|told| told.contains("is used by party")));
}

#[test]
fn owners_are_shown_by_file_by_hook_and_without_logic() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "effects");
   desk.set("uses_hook", "speed");
   let shown = desk.rows("owners");
   assert!(shown.contains(&"Shock".to_string()) && !shown.contains(&"Scorch".to_string()));
   desk.set("uses_hook", "(any hook)");
   desk.set("grouping", "file");
   assert_eq!(desk.rows("owners")[0], MOVES);
   desk.set("grouping", "kind");
   assert!(!desk.rows("owners").contains(&"flinch".to_string()));
   desk.set("has_logic", "false");
   desk.set("owners", "volatile:flinch");
   desk.press("logic.add");
   assert!(text_of(&desk, "effects/conditions.ceffect").contains("volatile \"flinch\" {}"));
}

#[test]
fn a_hook_picked_before_saving_is_still_picked_after() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "effects");
   desk.set("owners", "passive:Insight");
   let pick = |desk: &mut BattleDesk, label: &str| {
      let choices = desk.element("hook").choices;
      let hook = choices.iter().find(|hook| hook.label == label);
      let key = hook.expect("the hook is offered").key.clone();
      desk.set("hook", &key);
   };
   pick(&mut desk, "on switch_in");
   desk.press("handler.add");
   assert!(desk.window.save());
   pick(&mut desk, "on turn_start");
   desk.press("handler.set");
   let handlers = desk.rows("handlers");
   assert_eq!(handlers.last().map(String::as_str), Some("on turn_start"));
}

#[test]
fn a_statement_goes_above_below_or_into_another() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "effects");
   desk.set("owners", "move:Night Pulse");
   desk.set("blocks", "stmt:handlers/0/body/0");
   let heal = desk.element("palette").rows;
   let heal = heal
      .iter()
      .find(|row| row.cells[0] == "heal")
      .expect("a template");
   desk.input("palette", Input::ActivateRow(heal.key.clone()));
   let added = "stmt:handlers/0/body/1";
   assert_eq!(desk.element("blocks").value, added);
   let text = desk.element("blocks").rows;
   let text = text
      .iter()
      .find(|row| row.key == added)
      .expect("it is there")
      .cells[0]
      .clone();
   let place_of = |desk: &BattleDesk| {
      let rows = desk.element("blocks").rows;
      let own = rows.iter().find(|row| row.cells[0] == text);
      own.map(|row| row.key.clone()).unwrap_or_default()
   };
   let drop = |desk: &mut BattleDesk, other: &str, side: Side| {
      let from = place_of(desk);
      desk.input("blocks", Input::DropBeside(from, other.to_string(), side));
   };
   drop(&mut desk, "stmt:handlers/0/body/0", Side::Above);
   assert_eq!(place_of(&desk), "stmt:handlers/0/body/0");
   drop(&mut desk, "stmt:handlers/0/body/1/then/0", Side::Below);
   assert_eq!(place_of(&desk), "stmt:handlers/0/body/0/then/1");
   drop(&mut desk, "handler:handlers/0", Side::Above);
   assert_eq!(place_of(&desk), "stmt:handlers/0/body/0");
   let from = place_of(&desk);
   desk.input(
      "blocks",
      Input::DropRow(from, "stmt:handlers/0/body/1".to_string()),
   );
   assert_eq!(place_of(&desk), "stmt:handlers/0/body/0/then/2");
   desk.press("statement.delete");
   assert_eq!(place_of(&desk), "");
}

#[test]
fn a_problem_of_another_source_is_shown_at_its_place() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let project = starter_game(&place);
   let passives = "data/effects/passives.ceffect";
   let text = std::fs::read_to_string(place.file(passives)).expect("the source is there");
   let broken = text.replacen("immune;", "inflict holder Nothing;", 1);
   assert_ne!(broken, text);
   place.write(passives, &broken);
   let line = broken
      .lines()
      .position(|line| line.contains("holder Nothing"))
      .expect("the line");
   let mut desk = BattleDesk::open(&project, "effects");
   desk.set("owners", "move:Night Pulse");
   let problems = desk.element("diagnostics").rows;
   let problem = problems
      .iter()
      .find(|row| row.cells[0].contains("passives.ceffect"))
      .expect("it is told");
   desk.input("diagnostics", Input::ActivateRow(problem.key.clone()));
   let source = desk.element("source");
   assert_eq!(source.label, "effects/passives.ceffect");
   assert_eq!(source.reveal.line, line + 1);
   assert!(source.reveal.column > 1);
}

#[test]
fn fields_say_their_range_and_undo_renames_with_their_logic() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "effects");
   desk.set("owners", "move:Night Pulse");
   desk.set("blocks", "stmt:handlers/0/body/3/then/0");
   desk.set("field:delta", "2");
   assert_eq!(desk.said("field:delta.range"), "range 2..2");
   desk.set("field:quiet", "true");
   desk.set("field:who", "user");
   assert!(text_of(&desk, MOVES).contains("stage user intelligence 2 quiet;"));

   let before = text_of(&desk, MOVES);
   desk.show("moves");
   desk.set("entries", "Night Pulse");
   desk.press("entry.rename");
   desk.answer([("name", "Dark Pulse")]);
   assert!(text_of(&desk, MOVES).contains("move \"Dark Pulse\""));
   desk.show("effects");
   desk.page().undo();
   assert_eq!(text_of(&desk, MOVES), before);
   assert!(desk.names("moves").contains(&"Night Pulse".to_string()));
}

#[test]
fn a_scenario_keeps_what_its_form_does_not_show() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let project = starter_game(&place);
   let rich = r#"{"schema": "capsule.bench/1", "name": "rich", "format": "Double", "seed": 5, "no_escape": true,
      "field": {"weather": "Storm", "weather_turns": 3}, "parties": [
         {"side": 0, "controller": "human", "members": [{"species": "Breezle", "level": 9, "moves": ["Strike", "Flare Claw"]},
            {"species": "Sproutle", "level": 9}]},
         {"side": 1, "controller": "ai", "data": "Scholar Wen"}],
      "pokes": [{"party": 0, "member": 0, "stages": {"defence": -2}}],
      "choices": [{"move": "Flare Claw", "target": 2}, [{"move": 0}, "first"]],
      "answers": [{"learn_move": 1}], "stop": {"turns": 2}, "trace": {"vm": true}, "step_limit": 500}"#;
   let rich = rich.replace("capsule.bench/1", studio_core::battle::bench::SCENARIO_SCHEMA);
   place.write("bench/rich.json", &rich);
   place.write(
      "bench/old.json",
      &rich
         .replace("\"rich\"", "\"old\"")
         .replace("\"stages\": {\"defence\": -2}", "\"status_turns\": 2"),
   );
   let mut desk = BattleDesk::open(&project, "bench");
   let scenarios = desk.element("scenarios").rows;
   let find = |name: &str| {
      let row = scenarios.iter().find(|row| row.cells[0].contains(name));
      row.expect("it is listed").key.clone()
   };
   desk.set("scenarios", &find("rich"));
   assert_eq!(desk.element("form.format").value, "Double");
   assert_eq!(
      desk.element("form.choices").value,
      "move Flare Claw @2\nmove 0 | first"
   );
   assert_eq!(desk.element("form.pokes").rows[0].cells[9], "defence -2");
   assert_eq!(
      desk.element("form.members").rows[0].cells[4],
      "Strike, Flare Claw"
   );
   desk.set("form.seed", "5");
   assert_eq!(scenario(&desk, "rich"), parse(&rich).expect("JSON"));
   desk.set("form.seed", "6");
   assert_eq!(scenario(&desk, "rich").integer("step_limit"), Some(500));
   desk.edit("form.members", "0", 1, "lots");
   assert!(
      desk.said("form.problem").contains("'lots' is not a number"),
      "{}",
      desk.said("form.problem")
   );

   // A party of the data becomes the scenario's own when its name is taken out.
   desk.set("form.parties", "1");
   assert!(!desk.element("form.members").enabled);
   desk.edit("form.parties", "1", 3, "");
   let parties = scenario(&desk, "rich").entries("parties").to_vec();
   assert!(!parties[1].has("data") && !parties[1].entries("members").is_empty());

   desk.press("scenario.migrate");
   let pokes = scenario(&desk, "old").entries("pokes").to_vec();
   assert_eq!(pokes[0].integer("status_counter"), Some(2));
   assert!(!desk.has("scenario.migrate"));
}
