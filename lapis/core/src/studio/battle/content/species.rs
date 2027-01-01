//! The panel of the species: types, stats, passives, own fields, eggs, learnset, held items and growth.

use std::rc::Rc;

use super::growth::GrowthTabs;
use crate::battle::Kind as ListKind;
use crate::battle::members::{LEARNSET_KEY, TEACHABLE_KEY};
use crate::battle::rules::StatInput;
use crate::compilers::battle::common::U16_MAX;
use crate::compilers::ruleset::contract::MAX_TYPES_PER;
use crate::json::{Json, plain};
use crate::studio::battle::{BattleSession, Desk, EntryList, NONE_TEXT, Panel, choice_of, chosen, row};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::page::Answer;

/// What the ids of elements that stand once per place or name start with.
const TYPE: &str = "type:";
const BASE: &str = "base:";
const PASSIVE: &str = "passive:";
const FIELD: &str = "field:";
const PREVIEW_INPUT: &str = "input:";
/// What the ids of the growth tabs' elements start with.
const GROWTH: &str = "growth.";

/// The table of the learnset.
const LEARNSET: &str = "learnset";

const TEACHABLE_NOTE: &str = "(none listed: any move while no species lists any)";
const NOTHING_HELD: &str = "(none: an unowned creature holds nothing)";

/// The panel.
pub struct SpeciesPanel {
   desk: Desk,
   entries: EntryList,
   learn_level: i64,
   learn_move: String,
   /// The chosen rows of the learnset, and the species they are of.
   learned: Vec<usize>,
   learned_of: Option<String>,
   held_item: String,
   chance: String,
   /// The level of the stats shown; 0 for the highest.
   preview_level: i64,
   preview_inputs: [i64; StatInput::ALL.len()],
   growth: GrowthTabs,
}

impl SpeciesPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::new(session),
         entries: EntryList::new(ListKind::Species),
         learn_level: 1,
         learn_move: String::new(),
         learned: Vec::new(),
         learned_of: None,
         held_item: String::new(),
         chance: String::new(),
         preview_level: 0,
         preview_inputs: [0; StatInput::ALL.len()],
         growth: GrowthTabs::new(session),
      }
   }

   fn entry(&self) -> Option<Json> {
      let name = self.entries.chosen()?;
      let entry = self.desk.project.entry(ListKind::Species, name).ok()?;
      Some(entry.clone())
   }

   fn set(&mut self, key: &str, value: Option<Json>, label: &str) {
      if let Some(name) = self.entries.chosen() {
         self.desk.set_field(ListKind::Species, name, key, value, label);
      }
   }

   // -- types, stats, passives ---------------------------------------------------------------------------------------

   /// The types shown: one place per type a species can have, at least those it has.
   fn shown_types(&self, entry: &Json) -> Vec<String> {
      let own = texts(entry, "types");
      let count = self.desk.project.types_per_species().max(own.len() as i64);
      let mut shown = own;
      shown.resize(count.clamp(1, MAX_TYPES_PER) as usize, String::new());
      shown
   }

   fn type_row(&self, entry: &Json) -> Element {
      let names = self.desk.project.names(ListKind::Types);
      let shown = self.shown_types(entry);
      let boxes = shown.iter().enumerate().map(|(at, own)| {
         let id = format!("{TYPE}{at}");

         if at == 0 {
            return choice_of(&id, "", own, &names);
         }

         let own = if own.is_empty() { NONE_TEXT } else { own };
         choice_of(&id, "", own, with_none(&names))
      });
      labelled("types", &self.desk.words("type"), boxes)
   }

   fn set_type(&mut self, entry: &Json, at: usize, value: &str) {
      let mut shown = self.shown_types(entry);

      if let Some(own) = shown.get_mut(at) {
         *own = value.to_string();
      }

      let kept = shown.iter().enumerate();
      let kept = kept.filter(|(at, own)| *at == 0 || chosen(own).is_some());
      let types = Json::array(kept.map(|(_, own)| own.as_str()));
      self.set("types", Some(types), "Set types");
   }

   /// The base stats: one number per stat.
   fn bases(&self, entry: &Json) -> Vec<i64> {
      let given = entry.entries("base").iter();
      let mut bases: Vec<i64> = given.map(|value| value.as_integer().unwrap_or(1)).collect();
      bases.resize(self.desk.project.stat_labels().len(), 1);
      bases
   }

   fn base_row(&self, entry: &Json) -> Element {
      let bases = self.bases(entry).into_iter().enumerate();
      let labels = self.desk.project.stat_labels();
      let boxes =
         bases.map(|(at, value)| Element::number(format!("{BASE}{at}"), &labels[at], value, 1, U16_MAX));
      let title = format!("Base {}", self.desk.words("stat"));
      labelled("bases", &title, boxes)
   }

   fn passives(&self, entry: &Json) -> Vec<Json> {
      let mut passives = entry.entries("passives").to_vec();
      let slots = self.desk.project.passive_slot_names().len();
      passives.resize(slots, Json::Null);
      passives
   }

   fn passive_row(&self, entry: &Json) -> Element {
      let names = with_none(&self.desk.project.names(ListKind::Passives));
      let slots = self.desk.project.passive_slot_names();
      let own = self.passives(entry);
      let boxes = slots.iter().zip(&own).enumerate().map(|(at, (slot, own))| {
         let shown = own.as_text().unwrap_or(NONE_TEXT);
         let tip = format!(
            "the passive of the slot {} (Structure > Passive slots)",
            crate::json::repr_text(slot)
         );
         choice_of(&format!("{PASSIVE}{at}"), slot, shown, &names).with_tip(tip)
      });
      let title = format!("{} (per slot)", self.desk.words("passive"));
      labelled("passives", &title, boxes)
   }

   fn set_passive(&mut self, entry: &Json, at: usize, value: &str) {
      let mut passives = self.passives(entry);

      if let Some(own) = passives.get_mut(at) {
         *own = chosen(value).map_or(Json::Null, Json::from);
      }

      while passives.last().is_some_and(Json::is_null) {
         passives.pop();
      }

      let label = format!("Set {}", self.desk.words("passive"));
      self.set("passives", Some(Json::Array(passives)), &label);
   }

   // -- own fields and eggs ------------------------------------------------------------------------------------------

   fn field_row(&self, species: &str) -> Element {
      let values = self
         .desk
         .project
         .species_field_values(species)
         .unwrap_or_default();

      if values.is_empty() {
         let none = Element::text("fields.none", "none (Structure > Species fields)");
         return labelled("fields", "Species fields", [none]);
      }

      let boxes = values.iter().map(|own| {
         let id = format!("{FIELD}{}", own.field.name);
         let missing = if own.is_own {
            String::new()
         } else {
            format!(" (the field's default {})", plain(&own.field.default))
         };
         let tip = format!("species.{}: 0-{}{missing}", own.field.name, own.field.highest);
         let number = own.value.as_integer();
         let names = &own.field.values;

         if names.is_empty() {
            let number = number.unwrap_or_default();
            let number = Element::number(id, &own.field.name, number, 0, own.field.highest);
            return number.with_tip(tip).by_default(!own.is_own);
         }

         let named = number.and_then(|number| names.get(usize::try_from(number).ok()?));
         let shown = named.cloned().unwrap_or(plain(&own.value));
         choice_of(&id, &own.field.name, &shown, names)
            .with_tip(tip)
            .by_default(!own.is_own)
      });
      labelled("fields", "Species fields", boxes)
   }

   fn set_species_field(&mut self, name: &str, value: Json) {
      let Some(species) = self.entries.chosen().map(str::to_string) else {
         return;
      };
      let values = self.desk.project.species_field_values(&species);
      let is_same = values
         .iter()
         .flatten()
         .any(|own| own.field.name == name && own.value == value);

      if !is_same {
         self.desk.edit("Set species field", |project| {
            project.set_species_field_value(&species, name, value)
         });
      }
   }

   fn egg_row(&self, species: &str) -> Element {
      let eggs = self.desk.project.species_eggs(species).ok().flatten();
      let Some(eggs) = eggs else {
         let has_eggs = self.desk.project.eggs().is_some();
         let text = if has_eggs {
            ""
         } else {
            "no eggs (Structure > Nursery)"
         };
         let boxes = [
            Element::number("eggs.cycles", "hatch cycles", 0, 0, 0).when(false),
            Element::number("eggs.look", "egg look", 0, 0, 0).when(false),
            Element::text("eggs.info", text),
         ];
         return labelled("eggs", "Eggs", boxes);
      };
      let steps = eggs
         .steps
         .iter()
         .map(|(method, steps)| format!("{method}: {steps} steps"));
      let steps = steps.collect::<Vec<_>>().join(", ");
      let steps = if steps.is_empty() {
         "no method delivers eggs"
      } else {
         &steps
      };
      let drawn = eggs.sprite.as_deref().unwrap_or("the game's own egg drawing");
      let look = if eggs.look.is_some() {
         String::new()
      } else {
         format!("; every egg shows {drawn}")
      };
      let (own_look, most_look) = eggs
         .look
         .as_ref()
         .map(|(_, own, most)| (*own, *most))
         .unwrap_or_default();
      let boxes = [
         Element::number("eggs.cycles", "hatch cycles", eggs.cycles, 0, eggs.most_cycles),
         Element::number("eggs.look", "egg look", own_look, 0, most_look).when(eggs.look.is_some()),
         Element::text("eggs.info", format!("an egg hatches after {steps}{look}")),
      ];
      labelled("eggs", "Eggs", boxes)
   }

   fn set_egg_field(&mut self, is_look: bool, value: i64) {
      let species = self.entries.chosen().unwrap_or_default();
      let eggs = self.desk.project.species_eggs(species).ok().flatten();
      let field = eggs.and_then(|eggs| {
         if is_look {
            eggs.look.map(|(field, ..)| field)
         } else {
            Some(eggs.cycles_field)
         }
      });
      field
         .iter()
         .for_each(|field| self.set_species_field(field, value.into()));
   }

   // -- what it learns -----------------------------------------------------------------------------------------------

   fn learnset(&self, entry: &Json) -> Element {
      let rows = entry
         .entries(LEARNSET_KEY)
         .iter()
         .enumerate()
         .map(|(at, learned)| {
            let cell = |place: usize| {
               let learned = learned.as_array();
               learned.map_or(Some("?".to_string()), |learned| learned.get(place).map(plain))
            };
            let cells = [cell(0), cell(1)].map(Option::unwrap_or_default);
            Row::new(at.to_string(), cells)
         });
      let keys: Vec<String> = self.learned.iter().map(ToString::to_string).collect();
      let columns = [("Level", CellForm::Text), ("Move", CellForm::Text)];
      let mark = crate::studio::form::KEY_MARK.to_string();
      let mut table = Element::table(LEARNSET, keys.join(&mark), columns, rows.collect()).growing();
      table.many = true;
      let project = &self.desk.project;
      let level = self.desk.word("level");
      let add = vec![
         Element::number("learn.level", level, self.learn_level, 1, project.level_max()),
         choice_of("learn.move", "", &self.learn_move, project.names(ListKind::Moves)),
         Element::button("learn.add", "Add", ""),
         Element::button("learn.remove", "Remove selected", "").when(!self.learned.is_empty()),
      ];
      let taught = texts(entry, TEACHABLE_KEY).join(", ");
      let taught = if taught.is_empty() {
         TEACHABLE_NOTE
      } else {
         &taught
      };
      let teach = [
         Element::text("teach.moves", taught),
         Element::button("teach.add", "Add move", "The learn row's move can be taught"),
         Element::button("teach.remove", "Remove move", "The learn row's move cannot"),
      ];
      Element::section(
         "learning",
         "Learnset",
         true,
         vec![table, row("learn", add), labelled("teach", "Teachable", teach)],
      )
   }

   fn remove_learned(&mut self, entry: &Json) {
      let rows = entry.entries(LEARNSET_KEY).iter().enumerate();
      let kept = rows
         .filter(|(at, _)| !self.learned.contains(at))
         .map(|(_, learned)| learned.clone());
      let kept = Json::Array(kept.collect());
      self.learned.clear();
      self.set(LEARNSET_KEY, Some(kept), "Remove learnset rows");
   }

   fn learn_input(&mut self, id: &str, input: &Input) {
      let Some(species) = self.entries.chosen().map(str::to_string) else {
         return;
      };
      let (level, name) = (self.learn_level, self.learn_move.clone());

      match id {
         "learn.level" => self.learn_level = input.number().unwrap_or(level),
         "learn.move" => self.learn_move = input.text().unwrap_or_default().to_string(),
         _ if name.is_empty() => {}
         "learn.add" => {
            self
               .desk
               .edit("Learn move", |project| project.learn(&species, level, &name));
         }
         "teach.add" | "teach.remove" => {
            self.desk.edit("Teachable", |project| {
               project.set_teachable(&species, &name, id == "teach.add")
            });
         }
         _ => {}
      }
   }

   // -- held items ---------------------------------------------------------------------------------------------------

   fn held_row(&self, species: &str) -> Element {
      let project = &self.desk.project;
      let held = project
         .unowned_items_text(species)
         .unwrap_or_else(|problem| format!("({problem})"));
      let held = if held.is_empty() { NOTHING_HELD } else { &held };
      let draw = project.item_draw_text();
      let tip = if draw.is_empty() {
         "no species lists items: a battle draws nothing".to_string()
      } else {
         format!("{draw} at the start of a battle")
      };
      let has_item = !self.held_item.is_empty();
      let button = |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(has_item);
      let elements = [
         Element::text("held.items", held).with_tip(tip),
         choice_of("held.item", "", &self.held_item, project.names(ListKind::Items)),
         Element::line("held.chance", "chance", &self.chance)
            .with_hint("5%")
            .with_tip("the chance an unowned creature holds the item: a percentage or a fraction"),
         button(
            "held.set",
            "Set",
            "List the item with this chance, or change its chance",
         )
         .when(has_item && !self.chance.trim().is_empty()),
         button("held.remove", "Remove", "Take the item out of the list"),
         button("held.up", "Up", "Earlier in the draw"),
         button("held.down", "Down", "Later in the draw"),
      ];
      labelled("held", "Held items (unowned)", elements)
   }

   fn held_input(&mut self, part: &str, input: &Input) {
      let Some(species) = self.entries.chosen().map(str::to_string) else {
         return;
      };
      let item = self.held_item.clone();
      let chance = self.chance.trim().to_string();

      match part {
         "item" => self.held_item = input.text().unwrap_or_default().to_string(),
         "chance" => self.chance = input.text().unwrap_or_default().to_string(),
         _ if item.is_empty() => {}
         "set" if !chance.is_empty() => {
            self.desk.edit("Unowned held item", |project| {
               project.set_unowned_item(&species, &item, &chance.as_str().into())
            });
         }
         "remove" => {
            self.desk.edit("Remove unowned held item", |project| {
               project.remove_unowned_item(&species, &item)
            });
         }
         "up" | "down" => {
            let distance = if part == "up" { -1 } else { 1 };
            self.desk.edit("Move unowned held item", |project| {
               project.move_unowned_item(&species, &item, distance)
            });
         }
         _ => {}
      }
   }

   // -- stats --------------------------------------------------------------------------------------------------------

   fn shown_level(&self) -> i64 {
      let most = self.desk.project.level_max();
      if self.preview_level == 0 {
         most
      } else {
         self.preview_level.min(most)
      }
   }

   fn stats_text(&self, species: &str) -> String {
      let labels = self.desk.project.stat_labels();
      let values = self.preview_inputs.map(|value| vec![value; labels.len()]);
      let held = self.desk.project.stat_inputs();
      let of = |at: usize| {
         let is_held = held.iter().any(|(input, _)| *input == StatInput::ALL[at]);
         if is_held { values[at].as_slice() } else { &[] }
      };
      let stats = self
         .desk
         .project
         .stats(species, self.shown_level(), [of(0), of(1), of(2)], None);

      match stats {
         Ok(stats) => {
            let stats = labels
               .iter()
               .zip(stats)
               .map(|(label, stat)| format!("{label} {stat}"));
            stats.collect::<Vec<_>>().join("  ")
         }
         Err(problem) => format!("({problem})"),
      }
   }

   fn stats_row(&self, species: &str) -> Element {
      let title = format!("{} at", self.desk.words("stat"));
      let level = self.desk.word("level");
      let most = self.desk.project.level_max();
      let mut elements = vec![Element::number(
         "preview.level",
         level,
         self.shown_level(),
         1,
         most,
      )];
      let inputs = self.desk.project.stat_inputs().into_iter();
      elements.extend(inputs.filter_map(|(input, most)| {
         let at = StatInput::ALL.iter().position(|own| *own == input)?;
         let label = self.desk.word(input.concept());
         let value = self.preview_inputs[at].min(most);
         Some(Element::number(
            format!("{PREVIEW_INPUT}{at}"),
            label,
            value,
            0,
            most,
         ))
      }));
      elements.push(Element::text("preview.stats", self.stats_text(species)));
      labelled("preview", &title, elements)
   }

   fn details(&self) -> Vec<Element> {
      let (Some(species), Some(entry)) = (self.entries.chosen(), self.entry()) else {
         return vec![self.desk.errors()];
      };
      let growth = entry.text("growth").unwrap_or_default();
      let growths = self.desk.project.growth_names();
      let exp = entry.integer("exp_yield").unwrap_or_default();
      let numbers = vec![
         choice_of("growth_name", &self.desk.word("growth"), growth, growths),
         Element::number(
            "exp_yield",
            format!("{} yield", self.desk.word("exp")),
            exp,
            0,
            U16_MAX,
         ),
      ];
      let sprite = |id: &str, label: &str| Element::line(id, label, entry.text(id).unwrap_or_default());
      vec![
         self.type_row(&entry),
         self.base_row(&entry),
         self.passive_row(&entry),
         self.field_row(species),
         self.egg_row(species),
         row("numbers", numbers),
         row(
            "sprites",
            vec![sprite("front", "Front sprite"), sprite("back", "Back sprite")],
         ),
         self.learnset(&entry),
         self.held_row(species),
         self.stats_row(species),
         self.growth.form(&self.desk, species).prefixed(GROWTH),
         self.desk.errors(),
      ]
   }

   /// An element that stands once per place or name.
   fn place_input(&mut self, id: &str, input: &Input, entry: &Json) {
      let place = |prefix: &str| id.strip_prefix(prefix)?.parse::<usize>().ok();
      let text = input.text().unwrap_or_default();

      if let Some(at) = place(TYPE) {
         self.set_type(entry, at, text);
      } else if let Some(at) = place(BASE) {
         let mut bases = self.bases(entry);

         if let (Some(own), Some(value)) = (bases.get_mut(at), input.number()) {
            *own = value;
            self.set("base", Some(Json::array(bases)), "Set base stats");
         }
      } else if let Some(at) = place(PASSIVE) {
         self.set_passive(entry, at, text);
      } else if let Some(at) = place(PREVIEW_INPUT) {
         if let (Some(own), Some(value)) = (self.preview_inputs.get_mut(at), input.number()) {
            *own = value;
         }
      } else if let Some(name) = id.strip_prefix(FIELD) {
         let fields = self.desk.project.species_fields();
         let is_named = fields
            .iter()
            .any(|field| field.name == name && !field.values.is_empty());
         let value = if is_named {
            text.into()
         } else {
            input.number().map_or(Json::Null, Json::from)
         };
         self.set_species_field(name, value);
      }
   }
}

/// The texts of a list.
fn texts(entry: &Json, key: &str) -> Vec<String> {
   let given = entry.entries(key).iter();
   given.filter_map(Json::as_text).map(str::to_string).collect()
}

/// Names after a choice for none.
fn with_none(names: &[String]) -> Vec<String> {
   let none = std::iter::once(NONE_TEXT.to_string());
   none.chain(names.iter().cloned()).collect()
}

/// Elements beside each other after a title.
fn labelled(id: &str, title: &str, elements: impl IntoIterator<Item = Element>) -> Element {
   let title = Element::text(format!("{id}.title"), title);
   row(id, std::iter::once(title).chain(elements).collect())
}

impl Panel for SpeciesPanel {
   fn id(&self) -> &'static str {
      "species"
   }

   fn title(&self) -> String {
      self.desk.project.kind_label(ListKind::Species, true)
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let project = Rc::clone(&self.desk.project);
      self.entries.refresh(&project);
      let species = self.entries.chosen().map(str::to_string);

      if species != self.learned_of {
         self.learned.clear();
         self.learned_of.clone_from(&species);
      }

      let first = |kept: &mut String, kind: ListKind| {
         if !project.has_entry(kind, kept) {
            *kept = project.names(kind).into_iter().next().unwrap_or_default();
         }
      };
      first(&mut self.learn_move, ListKind::Moves);
      first(&mut self.held_item, ListKind::Items);
      self.learn_level = self.learn_level.min(project.level_max());
      self.growth.refresh(&self.desk, species.as_deref());
   }

   fn form(&self) -> Element {
      let details = Element::group(Kind::Scroll, "details", self.details()).growing();
      Element::group(
         Kind::Split,
         "species",
         vec![self.entries.form(&self.desk), details],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.entries.input(&mut self.desk, id, &input) {
         return;
      }

      let Some(entry) = self.entry() else {
         return;
      };
      let text = input.text().unwrap_or_default().trim().to_string();

      if let Some(part) = id.strip_prefix(GROWTH) {
         let species = self.entries.chosen().unwrap_or_default().to_string();
         self.growth.input(&mut self.desk, &species, part, &input);
      } else if id.starts_with("learn.") && id != "learn.remove" || id.starts_with("teach.") {
         self.learn_input(id, &input);
      } else if let Some(part) = id.strip_prefix("held.") {
         self.held_input(part, &input);
      } else {
         match id {
            LEARNSET => {
               let keys = input.keys();
               self.learned = keys.iter().filter_map(|key| key.parse().ok()).collect();
            }
            "learn.remove" => self.remove_learned(&entry),
            "growth_name" => self.set("growth", Some(text.into()), "Set growth"),
            "exp_yield" => self.set(id, input.number().map(Json::from), "Set exp_yield"),
            "front" | "back" => {
               let value = (!text.is_empty()).then(|| text.into());
               self.set(id, value, &format!("Set {id}"));
            }
            "eggs.cycles" | "eggs.look" => {
               let value = input.number().unwrap_or_default();
               self.set_egg_field(id == "eggs.look", value);
            }
            "preview.level" => self.preview_level = input.number().unwrap_or_default(),
            _ => self.place_input(id, &input, &entry),
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if let Some(part) = id.strip_prefix(GROWTH) {
         let species = self.entries.chosen().unwrap_or_default().to_string();
         self.growth.answer(&mut self.desk, &species, part, answer);
      } else {
         self.entries.answer(&mut self.desk, id, answer);
      }
   }

   fn choose(&mut self, what: &str) -> bool {
      self.entries.choose(&self.desk.project, what)
   }
}
