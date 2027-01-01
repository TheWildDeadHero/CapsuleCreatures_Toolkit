//! `capsule-studio battle FILE ...`: the entries of a game's battle data, its words and its formulas.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use studio_core::battle::data_templates;
use studio_core::battle::formulas::FormulaChange;
use studio_core::battle::members::MemberFields;
use studio_core::battle::presenters::{FOE_SIDE, TRACK_CUES, presenter_track, sprite_sizes};
use studio_core::battle::terms::default_terms;
use studio_core::battle::{BattleProject, Kind, formulas, split};
use studio_core::compilers::battle::texts::PLURAL_RULES;
use studio_core::json::{self, Json, Layout, repr_text};
use studio_core::plugins::battle_templates;
use studio_core::{Outcome, refuse};

use crate::parser::{Arguments, Parser, whole_number};

mod arguments;

use arguments::{register_entries, register_files, register_members, register_words};

/// The word that puts a term or a rule back to its default.
const TERM_RESET: &str = "-";

/// The word for the usual number of outcomes.
const DEFAULT_OUTCOMES: &str = "default";

/// The words each action of `unowned-items` takes.
const UNOWNED_ACTIONS: [(&str, usize); 4] = [("set", 2), ("remove", 1), ("up", 1), ("down", 1)];

/// How `show` prints an entry.
const ENTRY_LAYOUT: Layout = Layout {
   indent: Some(1),
   ascii: true,
};

/// The words that move an entry in a list, with how far.
pub const MOVES: [(&str, isize); 2] = [("up", -1), ("down", 1)];

/// The order the help lists the actions in.
const ORDER: &str = "new split info list show stats set add rename remove learn teachable unowned-items unowned-roll \
                     forget party presenter terms intro presenter-track chart rule validate stat role layout stage \
                     tier migrate condition flag tag category holder handler format turn learning exp generation \
                     transfer effect hooks formula pipeline point damage bench resource passive-slot message \
                     species-field pocket item-field item-logic shop testsave ai delayed-hit transform form yield \
                     transformation training recruit storage field-effect encounter field-action step-effect combine \
                     nursery calls context";

/// Adds the commands. Other areas add theirs to the same group with [`Parser::existing`].
pub fn register(top: &mut Parser) {
   let group = top.command("battle", "battle data (capsule.battle/1) and its ruleset");
   group.argument("file").help("battle.json");
   group.commands_named("ACTION");
   register_files(group);
   register_entries(group);
   register_members(group);
   register_words(group);
   super::battle_checks::register(group);
   super::battle_species_fields::register(group);
   super::battle_items::register(group);
   super::battle_messages::register(group);
   super::battle_test_saves::register(group);
   super::battle_growth::register(group);
   super::battle_ai::register(group);
   super::battle_effects::register(group);
   super::battle_bench::register(group);
   super::battle_pipelines::register(group);
   super::battle_turn::register(group);
   super::battle_generation::register(group);
   super::battle_nursery::register(group);
   super::battle_passive_slots::register(group);
   super::battle_recruiting::register(group);
   super::battle_storage::register(group);
   super::battle_step_effects::register(group);
   super::battle_conditions::register(group);
   super::battle_field::register(group);
   super::battle_resources::register(group);
   super::battle_calls::register(group);
   super::battle_combine::register(group);
   super::battle_context::register(group);
   super::battle_record::register(group);
   super::battle_stages::register(group);
   group.in_order(ORDER);
}

/// Opens the battle a command names.
pub fn open(given: &Arguments) -> Outcome<Rc<BattleProject>> {
   let path = Path::new(given.text("file"));

   if !path.exists() {
      refuse!(
         "{0} does not exist (create it with: battle {0} new)",
         path.display()
      );
   }

   BattleProject::open(path, None)
}

/// Saves the battle when it compiles for every platform of its game; else says why not.
pub fn save_if_valid(project: &BattleProject) -> Outcome<u8> {
   let errors = project.target_errors();

   if !errors.is_empty() {
      errors.iter().for_each(|error| println!("not saved: {error}"));
      return Ok(1);
   }

   project.save_all()?;
   Ok(0)
}

/// Changes the battle as one step and saves it when it compiles.
pub fn edit_and_save(
   project: &BattleProject,
   label: &str,
   change: impl FnOnce() -> Outcome<()>,
) -> Outcome<u8> {
   project.step(label, change)?;
   save_if_valid(project)
}

/// How far the `direction` a command names moves an entry.
pub fn distance(given: &Arguments) -> isize {
   let word = given.text("direction");
   MOVES
      .iter()
      .find(|(own, _)| *own == word)
      .map_or(0, |(_, distance)| *distance)
}

/// Refuses a move that had no room.
pub fn check_moved(is_moved: bool, what: &str, given: &Arguments) -> Outcome<()> {
   if !is_moved {
      let end = if distance(given) < 0 { "top" } else { "bottom" };
      refuse!("{what} is already at the {end}");
   }

   Ok(())
}

/// A value the user wrote: JSON, or else a text.
pub fn json_value(text: &str) -> Json {
   json::parse(text).unwrap_or_else(|_| text.into())
}

fn kind(given: &Arguments) -> Outcome<Kind> {
   Kind::named(given.text("kind"))
}

fn new(given: &Arguments) -> Outcome<u8> {
   let path = PathBuf::from(given.text("file"));
   let folder = path.parent().unwrap_or(Path::new(""));

   if let Some(name) = given.maybe("template") {
      return copy_template(name, &path);
   }

   let name = folder.file_name().map(|name| name.to_string_lossy().into_owned());
   let project = BattleProject::create(&path, &name.unwrap_or("battle".to_string()))?;
   println!(
      "created {}, {} and {}",
      project.battle().path().display(),
      project.structure().path().display(),
      project.ruleset().path().display()
   );
   Ok(0)
}

fn copy_template(name: &str, path: &Path) -> Outcome<u8> {
   let template = data_templates::find(name, &battle_templates())?;
   let files = template.files(None)?;
   let own = path.file_name().unwrap_or_default().to_string_lossy();

   if !files.iter().any(|file| *file == own) {
      refuse!(
         "template {} has no {own} (its files: {})",
         template.id,
         files.join(", ")
      );
   }

   let folder = path.parent().filter(|folder| !folder.as_os_str().is_empty());
   let folder = folder.unwrap_or(Path::new("."));
   let written = template.apply(folder, None)?;
   println!(
      "copied {} file(s) of {} into {}",
      written.len(),
      template.label(),
      folder.display()
   );
   Ok(0)
}

fn split_file(given: &Arguments) -> Outcome<u8> {
   let is_check = given.flag("check");
   let (structure, keys) = split(Path::new(given.text("file")), is_check)?;
   let verb = if is_check { "would move" } else { "moved" };
   let shown = if keys.is_empty() {
      "none".to_string()
   } else {
      keys.join(", ")
   };
   println!(
      "{}: {verb} {} structure key(s) to {} ({shown})",
      given.text("file"),
      keys.len(),
      structure.file_name().unwrap_or_default().to_string_lossy()
   );
   Ok(0)
}

fn info(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let battle = match project.compile(None) {
      Ok(battle) => battle,
      Err(problem) => {
         println!("{problem}");
         return Ok(1);
      }
   };
   // The first item and the first status stand for none.
   println!(
      "{} types, {} categories, {} moves, {} species, {} parties, {} presenters, {} formats, {} passives, {} items, \
       {} statuses, {} weathers, {} traits",
      battle.types.len(),
      battle.categories.len(),
      battle.moves.len(),
      battle.species.len(),
      battle.parties.len(),
      battle.presenters.len(),
      battle.formats.len(),
      battle.passives.len(),
      battle.items.len() - 1,
      battle.statuses.len() - 1,
      battle.weathers.len(),
      battle.traits.len()
   );
   println!(
      "record {} bytes ({} bits), layout hash 0x{:08X}",
      battle.layout.bytes, battle.layout.bits, battle.layout.hash
   );

   for row in project.formula_report().unwrap_or_default() {
      let mark = if row.clamp_active {
         " (clamp can engage)"
      } else {
         ""
      };
      println!(
         "  {}: [{}, {}] -> [{}, {}]{mark}",
         row.name, row.bounds.0, row.bounds.1, row.range.0, row.range.1
      );
   }

   Ok(0)
}

fn list(given: &Arguments) -> Outcome<u8> {
   let names = open(given)?.names(kind(given)?);
   names.iter().for_each(|name| println!("{name}"));
   Ok(0)
}

fn show(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   println!(
      "{}",
      ENTRY_LAYOUT.format(&*project.entry(kind(given)?, given.text("name"))?)
   );
   Ok(0)
}

fn stats(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let names = project.stat_keys();
   let of_all = |name: &str| vec![given.whole(name); names.len()];
   let [genes, training, awaken] = ["genes", "training", "awaken"].map(of_all);
   let values = project.stats(
      given.text("species"),
      given.whole("level"),
      [&genes, &training, &awaken],
      given.maybe("trait"),
   )?;
   let shown: Vec<String> = names
      .iter()
      .zip(values)
      .map(|(name, value)| format!("{name} {value}"))
      .collect();
   println!("{}", shown.join(" "));
   Ok(0)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let value = json_value(given.text("value"));
   let kind = kind(given)?;
   edit_and_save(&project, "Set", || {
      project.set_field(kind, given.text("name"), given.text("key"), value)
   })
}

fn add(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (kind, name) = (kind(given)?, given.text("name"));
   project.step("Add", || project.add_entry(kind, name, given.maybe("copy_of")))?;
   println!("added {} {}", kind.singular(), repr_text(name.trim()));
   save_if_valid(&project)
}

fn rename(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let kind = kind(given)?;
   let count = project.step("Rename", || {
      project.rename_entry(kind, given.text("old"), given.text("new"))
   })?;
   println!("renamed; {count} reference(s) updated");
   save_if_valid(&project)
}

fn remove(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let kind = kind(given)?;
   edit_and_save(&project, "Remove", || {
      project.remove_entry(kind, given.text("name"))
   })
}

fn learn(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Learn", || {
      project.learn(given.text("species"), given.whole("level"), given.text("move"))
   })
}

fn teachable(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let species = given.text("species");
   let Some(action) = given.maybe("action") else {
      let shown = project.teachable(species)?.map(|moves| moves.join(", "));
      println!(
         "{}",
         shown
            .as_deref()
            .unwrap_or("(no list: any move while no species lists teachable moves)")
      );
      return Ok(0);
   };
   let Some(name) = given.maybe("move") else {
      refuse!("teachable SPECIES add|remove MOVE");
   };
   let is_changed = project.step("Teachable", || {
      project.set_teachable(species, name, action == "add")
   })?;
   say_unchanged(&project, species, is_changed)
}

/// Says when an edit changed nothing, and saves.
fn say_unchanged(project: &BattleProject, name: &str, is_changed: bool) -> Outcome<u8> {
   if !is_changed {
      println!("{name}: unchanged");
   }

   save_if_valid(project)
}

fn unowned_items(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let species = given.text("species");
   let Some(action) = given.maybe("action") else {
      let items = project.unowned_items_text(species)?;
      println!("{}", if items.is_empty() { "(none)" } else { &items });
      print_draw(&project);
      return Ok(0);
   };
   let words = given.list("args");
   let count = UNOWNED_ACTIONS
      .iter()
      .find(|(own, _)| *own == action)
      .map(|(_, count)| *count);

   if count != Some(words.len()) {
      refuse!("unowned-items SPECIES set ITEM CHANCE | remove ITEM | up ITEM | down ITEM");
   }

   let item = &words[0];
   let is_changed = project.step("Unowned held items", || match action {
      "set" => project.set_unowned_item(species, item, &words[1].as_str().into()),
      "remove" => project.remove_unowned_item(species, item),
      "up" => project.move_unowned_item(species, item, -1),
      _ => project.move_unowned_item(species, item, 1),
   })?;
   say_unchanged(&project, species, is_changed)
}

fn print_draw(project: &BattleProject) {
   let draw = project.item_draw_text();

   if !draw.is_empty() {
      println!("({draw})");
   }
}

fn unowned_roll(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let now = project.item_draw();
   let (outcomes, empty) = (given.maybe("out_of"), given.maybe("empty"));

   if outcomes.is_none() && empty.is_none() {
      println!(
         "out_of {}, empty {}",
         project.outcomes_text(DEFAULT_OUTCOMES),
         now.empty
      );
      print_draw(&project);

      if given.flag("explain") {
         project
            .item_draw_lines()
            .iter()
            .for_each(|line| println!("{line}"));
      }

      return Ok(0);
   }

   let outcomes = match outcomes {
      None => now.outcomes.and_then(|outcomes| outcomes.as_integer()),
      Some(DEFAULT_OUTCOMES) => None,
      Some(word) => match whole_number(word) {
         Some(number) => Some(number),
         None => refuse!("--out-of: a number or {}", repr_text(DEFAULT_OUTCOMES)),
      },
   };
   let is_changed = project.step("Unowned item draw", || project.set_item_draw(outcomes, empty))?;

   if !is_changed {
      println!("unchanged");
   }

   save_if_valid(&project)
}

fn forget(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (species, name) = (given.text("species"), given.text("move"));
   let count = project.step("Forget", || {
      project.forget(species, name, given.maybe_whole("level"))
   })?;

   if count == 0 {
      refuse!("{species} does not learn {name}");
   }

   save_if_valid(&project)
}

/// A whole number among an action's words.
fn number(word: &str) -> Outcome<i64> {
   match whole_number(word) {
      Some(number) => Ok(number),
      None => refuse!("invalid literal for int() with base 10: {}", repr_text(word)),
   }
}

fn party(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (party, words) = (given.text("party"), given.list("args"));
   edit_and_save(&project, "Party", || {
      if given.text("action") == "remove" {
         let [index] = &words[..] else {
            refuse!("party PARTY remove INDEX");
         };
         return project.remove_member(party, number(index)?);
      }

      let [species, level] = &words[..] else {
         refuse!("party PARTY add SPECIES LEVEL");
      };
      let moves = given.maybe("moves").filter(|moves| !moves.is_empty());
      let is_number = |slot: &&str| !slot.is_empty() && slot.chars().all(|c| c.is_ascii_digit());
      let slot = given.maybe("passive").map(|slot| {
         let index = Some(slot).filter(is_number).and_then(whole_number);
         index.map_or(slot.into(), Json::from)
      });
      let fields = MemberFields {
         moves: moves.map(|moves| moves.split(',').map(|name| name.trim().to_string()).collect()),
         item: given.maybe("item").map(str::to_string),
         passive: slot,
         genes: given.maybe_whole("genes"),
         own_trait: given.maybe("trait").map(str::to_string),
      };
      project.add_member(party, species, number(level)?, &fields)?;
      Ok(())
   })
}

fn presenter(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (party, name) = (given.text("party"), given.text("name"));
   edit_and_save(&project, "Presenter", || match given.text("action") {
      "attach" => project.attach_presenter(party, name),
      _ => project.detach_presenter(party, name),
   })
}

fn terms(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (concept, word) = (given.maybe("concept"), given.maybe("one"));

   if let Some(rule) = given.maybe("plural") {
      project.step("Plural rule", || {
         project.set_plural_rule((rule != TERM_RESET).then_some(rule))
      })?;

      if word.is_none() {
         return save_if_valid(&project);
      }
   }

   let Some(word) = word else {
      return print_terms(&project, concept);
   };
   edit_and_save(&project, "Term", || {
      let concept = concept.unwrap_or_default();

      if word == TERM_RESET {
         project.set_term(concept, None, None)
      } else {
         project.set_term(concept, Some(word), given.maybe("many"))
      }
   })
}

fn print_terms(project: &BattleProject, concept: Option<&str>) -> Outcome<u8> {
   if concept.is_none() {
      let rule = project.plural_rule().unwrap_or("default".to_string());
      println!("plural rule: {rule} ({})", PLURAL_RULES.join(", "));
   }

   let shown = project.terms();
   let mut is_known = false;

   for (term, missing) in shown.iter().zip(default_terms()) {
      if concept.is_some_and(|concept| concept != term.concept) {
         continue;
      }

      let mark = if *term == missing { "" } else { "  (game word)" };
      println!("{}: {} / {}{mark}", term.concept, term.one, term.many);
      is_known = true;
   }

   if let Some(concept) = concept.filter(|_| !is_known) {
      let known: Vec<&str> = shown.iter().map(|term| term.concept.as_str()).collect();
      refuse!(
         "unknown concept {} (concepts: {})",
         repr_text(concept),
         known.join(", ")
      );
   }

   Ok(0)
}

fn intro(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let lines = project.intro(given.text("party"), given.maybe("format"), FOE_SIDE)?;
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn track(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let battle = match project.compile(None) {
      Ok(battle) => battle,
      Err(problem) => {
         println!("error: {problem}");
         return Ok(1);
      }
   };
   let size = match given.maybe_wholes("size").as_deref() {
      Some([width, height]) => (*width, *height),
      _ => {
         let sprite = project
            .entry(Kind::Presenters, name)?
            .text("sprite")
            .map(str::to_string);
         let sizes = sprite_sizes(project.battle().path());
         sprite
            .and_then(|sprite| sizes.get(&sprite).copied())
            .unwrap_or((0, 0))
      }
   };
   let frames = presenter_track(
      &battle,
      name,
      given.maybe("format"),
      given.whole("side"),
      given.text("cue"),
      size,
   )?;

   for frame in frames {
      println!("{} {} {} {}", frame.frame, frame.x, frame.y, frame.alpha);
   }

   Ok(0)
}

fn chart(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let word = given.text("value");
   let value = match json_value(word) {
      // Python counts true and false as numbers.
      value @ (Json::Integer(_) | Json::Decimal(_) | Json::Bool(_)) => value,
      _ => word.into(),
   };
   edit_and_save(&project, "Chart", || {
      project.set_matchup(given.text("attacker"), given.text("defender"), &value)
   })
}

fn rule(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("slot");

   if given.flag("remove") {
      project
         .ruleset()
         .step("Remove formula", || project.remove_formula(name))?;
      return save_if_valid(&project);
   }

   let arguments = given.maybe("args").map(|words| {
      let words = words.split(',').map(str::trim).filter(|word| !word.is_empty());
      words.map(str::to_string).collect()
   });
   let range = given.maybe_wholes("range");
   let bound = |index: usize| range.as_ref().and_then(|range| range.get(index).copied());
   let change = FormulaChange {
      expression: given.maybe("expr").map(str::to_string),
      lowest: bound(0),
      highest: bound(1),
      arguments,
   };
   project
      .ruleset()
      .edit("Formula", |ruleset| formulas::set_formula(ruleset, name, &change))?;
   save_if_valid(&project)
}
