//! The panel of eggs and nurseries: what an egg is, who keeps creatures, and what takes eggs.

use std::rc::Rc;

use crate::battle::Kind as ListKind;
use crate::battle::structure::nursery_rules::{
   FEE_KEY, GAIN_KEY, NurseryRow, OwnValue, Stay, most_nurseries, most_nursery_slots,
};
use crate::compilers::battle::common::U16_MAX;
use crate::compilers::battle::nursery::{
   DEFAULT_EGG_NAME, DEFAULT_ODDS_SCALE, EGG_MEMBER_VARIABLE, MAX_EGG_NAME_CHARS, STAY_PARTS, STAY_RECORD,
   TRANSFER_EGGS,
};
use crate::json::Json;
use crate::studio::battle::{
   BattleSession, Desk, Manifest, NONE_TEXT, Panel, choice_of, chosen, column, cut, row,
};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};

const NOTE: &str = "An egg is an ordinary record with its egg role set and a hatch counter role holding the steps left; \
                    a method delivering eggs seeds the counter with the species' hatch cycles times its steps a cycle. \
                    Each run of the egg step effect takes its steps off every egg in the party (the `hatch` hook may \
                    change that) and an egg at 0 hatches, running the hatch script. A nursery holds records its method \
                    (kind nursery) checks on each run of the check step effect; scripts name one with `in NAME`, and \
                    mean the first one without it. Every system that uses records refuses eggs unless its flag below \
                    allows them.";

/// The names the rules for eggs state: the key, the title, and whether it may be none.
const EGG_NAMES: [(&str, &str, bool); 6] = [
   ("role", "Egg role", false),
   ("counter", "Hatch counter", false),
   ("cycles_field", "Hatch cycles field", false),
   ("step_effect", "Egg cycle (step effect)", false),
   ("hatch_script", "Hatch script", true),
   ("sprite_field", "Egg look field", true),
];

/// The elements about eggs and about the nursery shown begin with these.
const EGG: &str = "egg";
const NURSERY: &str = "nursery";

const WHICH: &str = "which";
const REFUSALS: &str = "refusals";
const TRANSFER: &str = "transfer";
const TAKES_COLUMN: usize = 2;

/// The levels gained the fees are shown for.
const FEE_LEVELS: [i64; 3] = [1, 5, 10];

/// The values that can have an expression of their own: the key, the titles of the switch and of the expression, the
/// pipeline it replaces, and an example.
const OWN_VALUES: [(&str, &str, &str, &str, &str); 2] = [
   (
      GAIN_KEY,
      "Held records gain experience per step",
      "Experience",
      "nursery_gain",
      "held.level / 10 + 1",
   ),
   (
      FEE_KEY,
      "Taking a record back costs",
      "Fee",
      "nursery_fee",
      "100 * levels_gained + 50",
   ),
];

/// The panel.
pub struct NurseryPanel {
   desk: Desk,
   /// The nursery shown.
   name: Option<String>,
   /// What the fees are for the nursery shown.
   fees: String,
   /// The edits and the nursery the fees were worked out for.
   read: Option<(Vec<u64>, Option<String>)>,
}

impl NurseryPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
         name: None,
         fees: String::new(),
         read: None,
      }
   }

   fn nursery(&self) -> Option<NurseryRow> {
      let name = self.name.as_deref()?;
      self.desk.project.nursery_row(Some(name))
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn eggs(&self) -> Element {
      let project = &self.desk.project;
      let eggs = project.eggs();
      let is_on = eggs.is_some();
      let text = |key: &str| eggs.as_ref().and_then(|eggs| eggs.text(key)).unwrap_or_default();
      let mut elements = vec![Element::check("has_eggs", "The game has eggs", is_on)];
      elements.extend(EGG_NAMES.map(|(key, title, can_be_none)| {
         let none = can_be_none.then(|| NONE_TEXT.to_string());
         let names = none
            .into_iter()
            .chain(project.egg_choices(key).unwrap_or_default());
         let value = match text(key) {
            "" if can_be_none && is_on => NONE_TEXT,
            value => value,
         };
         choice_of(&format!("{EGG}.{key}"), title, value, names).when(is_on)
      }));
      let name = match text("name") {
         "" if is_on => DEFAULT_EGG_NAME,
         name => name,
      };
      elements.extend([
         Element::line("egg.name", "Egg name", name).when(is_on),
         Element::line("egg.sprite", "Egg sprite", text("sprite"))
            .with_hint("sprite:NAME (none: the game draws eggs)")
            .when(is_on),
         Element::text("egg.info", self.egg_info(is_on)),
      ]);
      Element::section("eggs", "Eggs", true, elements)
   }

   fn egg_info(&self, is_on: bool) -> String {
      if !is_on {
         return "No eggs: no method may deliver eggs.".to_string();
      }

      let methods = self.desk.project.egg_methods().into_iter();
      let methods: Vec<String> = methods
         .map(|(name, steps)| format!("{name} ({steps} steps a cycle)"))
         .collect();
      let methods = if methods.is_empty() {
         "none".to_string()
      } else {
         methods.join(", ")
      };
      format!(
         "Methods delivering eggs: {methods}. The counter holds up to {} steps; the hatch script reads \
          {EGG_MEMBER_VARIABLE} (the egg's party slot).",
         self.desk.project.highest_hatch_counter()
      )
   }

   fn list_buttons(&self, names: &[String]) -> Vec<Element> {
      let is_on = self.name.is_some();
      let tip = "Scripts that name no nursery mean the first";
      vec![
         choice_of(WHICH, "Nursery", self.name.as_deref().unwrap_or_default(), names).when(is_on),
         Element::button("add", "Add", "Add a nursery after the others")
            .when((names.len() as i64) < most_nurseries()),
         Element::button("remove", "Remove", "Remove this nursery").when(is_on),
         Element::button("up", "Up", tip).when(is_on && self.name.as_ref() != names.first()),
         Element::button("down", "Down", tip).when(is_on && self.name.as_ref() != names.last()),
      ]
   }

   fn nurseries(&self) -> Element {
      let project = &self.desk.project;
      let row_shown = self.nursery();
      let is_on = row_shown.is_some();
      let whole = |value: Option<&Json>, usual: i64| value.and_then(Json::as_integer).unwrap_or(usual);
      let own = row_shown.as_ref();
      let slots = whole(own.map(|own| &own.slots), 1);
      let scale = whole(own.map(|own| &own.odds_scale), DEFAULT_ODDS_SCALE);
      let word = |text: Option<&String>| text.cloned().unwrap_or_default();
      let mut elements = vec![
         Element::check("has_nursery", "The game has a nursery", is_on),
         row("nursery.list", self.list_buttons(&project.nursery_names())),
         Element::line("nursery.name", "Name", self.name.as_deref().unwrap_or_default()).when(is_on),
         choice_of(
            "nursery.method",
            "Method (kind nursery)",
            &word(own.map(|own| &own.method)),
            project.nursery_method_choices(),
         )
         .when(is_on),
         choice_of(
            "nursery.check",
            "Check (step effect)",
            &word(own.map(|own| &own.check)),
            project.step_effect_names(),
         )
         .when(is_on),
         Element::number("nursery.slots", "Slots", slots, 1, most_nursery_slots()).when(is_on),
         Element::number("nursery.odds_scale", "Odds out of", scale, 1, U16_MAX).when(is_on),
      ];
      let parts = STAY_PARTS.join(", ");

      for (key, title, short, pipeline, example) in OWN_VALUES {
         let blank = OwnValue::default();
         let value = own.map_or(&blank, |own| value_of(own, key));
         elements.extend([
            Element::check(format!("{NURSERY}.{key}"), title, value.is_on).when(is_on),
            Element::line(format!("{NURSERY}.{key}.value"), short, &value.expression)
               .with_hint(format!("(the ruleset's {pipeline}) or e.g. {example}"))
               .with_tip(format!("{STAY_RECORD}.ROLE, {parts}, flag.NAME, var.NAME"))
               .when(value.is_on),
         ]);
      }

      elements.push(Element::text("fees", &self.fees));
      Element::section("nurseries", "Nurseries", true, elements)
   }

   fn refusals(&self) -> Vec<Element> {
      let project = &self.desk.project;
      let columns = [
         ("System", CellForm::Text),
         ("Entry", CellForm::Text),
         ("Takes eggs", CellForm::Check),
      ];
      let rows = project.egg_refusals().into_iter().map(|refusal| {
         let key = format!("{}:{}", refusal.system, refusal.name);
         let cells = [
            refusal.title.to_string(),
            refusal.name,
            refusal.takes_eggs.to_string(),
         ];
         Row::new(key, cells)
      });
      vec![
         Element::text(
            "refusals.title",
            "Egg refusals: a system takes eggs only when its flag says so",
         ),
         Element::table(REFUSALS, "", columns, rows.collect()).growing(),
         choice_of(
            TRANSFER,
            "Transferred eggs (no egg role)",
            project.transferred_eggs(),
            TRANSFER_EGGS,
         ),
      ]
   }

   fn fee_text(&self) -> String {
      let Some(own) = self.nursery() else {
         return String::new();
      };

      if !own.fee.is_on {
         return "Taking a record back is free.".to_string();
      }

      let project = &self.desk.project;
      let species = project.names(ListKind::Species).into_iter().next();
      let count = own.slots.as_integer().unwrap_or(1).max(1);
      let battle = project.compile(None).ok();
      let fees = FEE_LEVELS.map(|levels| {
         let stay = Stay {
            level: levels + 1,
            levels_gained: levels,
            count,
            slot: 0,
            species: species.as_deref(),
         };
         let fee = battle
            .as_ref()
            .and_then(|battle| battle.nursery_fee(Some(&own.name), &stay).ok());
         let fee = fee.map_or("?".to_string(), |fee| fee.to_string());
         format!("{levels} levels gained: {fee}")
      });
      let of = species.filter(|_| !own.fee.expression.is_empty());
      let of = of.map(|name| format!(" ({name})")).unwrap_or_default();
      format!("Fee{of}: {}", fees.join(", "))
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn switch(&mut self, id: &str, is_on: bool) {
      match (id, is_on) {
         ("has_eggs", true) => {
            self.desk.edit("Eggs", |project| {
               let values = project.egg_defaults()?;
               project.enable_eggs(&values.each_ref().map(String::as_str))
            });
         }
         ("has_eggs", false) => {
            self.desk.edit("No eggs", |project| project.disable_eggs());
         }
         (_, true) => {
            self.desk.edit("Nursery", |project| {
               let [method, check] = project.nursery_defaults()?;
               project.enable_nursery(&method, &check)
            });
         }
         (_, false) => {
            self
               .desk
               .edit("No nursery", |project| project.disable_nurseries());
         }
      }
   }

   fn set_egg(&mut self, key: &str, text: &str) {
      let Some(eggs) = self.desk.project.eggs() else {
         return;
      };
      let value = chosen(text).unwrap_or_default();
      let shortened = cut(value, MAX_EGG_NAME_CHARS);
      let value = if key == "name" { shortened.as_str() } else { value };
      let now = match eggs.text(key).unwrap_or_default() {
         "" if key == "name" => DEFAULT_EGG_NAME,
         now => now,
      };

      if now != value {
         self
            .desk
            .edit(&format!("Eggs {key}"), |project| project.set_egg(key, value));
      }
   }

   fn rename(&mut self, old: &str, new: &str) {
      let new = new.trim();

      if new == old {
         return;
      }

      let renamed = self.desk.edit("Rename nursery", |project| {
         project.rename_nursery(old, new)?;
         project.follow_nursery_in_scripts(old, new)
      });

      if renamed.is_some() {
         self.name = Some(new.to_string());
      }
   }

   fn set_nursery(&mut self, part: &str, input: &Input) {
      let (Some(name), Some(own)) = (self.name.clone(), self.nursery()) else {
         return;
      };
      let text = input.text().unwrap_or_default();
      let (key, value, is_same) = match part.split_once('.') {
         // An expression of its own; an empty one gives the value back to the ruleset.
         Some((key, _)) => (key, text.into(), value_of(&own, key).expression == text),
         None => match part {
            "name" => return self.rename(&name, text),
            GAIN_KEY | FEE_KEY => {
               let is_on = input.flag();
               (part, is_on.into(), value_of(&own, part).is_on == is_on)
            }
            "method" => (part, text.into(), own.method == text),
            "check" => (part, text.into(), own.check == text),
            _ => {
               let Some(number) = input.number() else {
                  return;
               };
               let now = if part == "slots" {
                  &own.slots
               } else {
                  &own.odds_scale
               };
               (part, number.into(), now.as_integer() == Some(number))
            }
         },
      };

      if !is_same {
         self.desk.edit(&format!("Nursery {key}"), |project| {
            project.set_nursery(Some(&name), key, value)
         });
      }
   }

   fn list_input(&mut self, id: &str, name: &str) {
      if id == "remove" {
         self
            .desk
            .edit("Remove nursery", |project| project.remove_nursery(name));
      } else {
         let distance = if id == "up" { -1 } else { 1 };
         self
            .desk
            .edit("Move nursery", |project| project.move_nursery(name, distance));
      }
   }

   fn add(&mut self) {
      let name = self.desk.project.new_nursery_name();
      let added = self.desk.edit("Add nursery", |project| {
         let [method, check] = project.nursery_defaults()?;
         project.add_nursery(&name, &method, &check)
      });

      if added.is_some() {
         self.name = Some(name);
      }
   }
}

fn value_of<'a>(nursery: &'a NurseryRow, key: &str) -> &'a OwnValue {
   if key == GAIN_KEY {
      &nursery.gain
   } else {
      &nursery.fee
   }
}

impl Panel for NurseryPanel {
   fn id(&self) -> &'static str {
      "nursery"
   }

   fn title(&self) -> String {
      "Nursery".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let names = self.desk.project.nursery_names();

      if !self.name.as_ref().is_some_and(|name| names.contains(name)) {
         self.name = names.into_iter().next();
      }

      let state = (self.desk.revisions(), self.name.clone());

      if self.read.as_ref() != Some(&state) {
         self.read = Some(state);
         self.fees = self.fee_text();
      }
   }

   fn form(&self) -> Element {
      let body = Element::group(
         Kind::Split,
         "body",
         vec![
            Element::group(
               Kind::Scroll,
               "left",
               vec![column("rules", vec![self.eggs(), self.nurseries()])],
            )
            .growing(),
            column("right", self.refusals()).growing(),
         ],
      );
      column(
         "nursery",
         vec![Element::note("note", NOTE), body.growing(), self.desk.errors()],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = input.text().unwrap_or_default();

      match (id, &input, self.name.clone()) {
         ("has_eggs" | "has_nursery", ..) => self.switch(id, input.flag()),
         (WHICH, Input::Value(name), _) => self.name = Some(name.clone()),
         ("add", ..) => self.add(),
         ("remove" | "up" | "down", _, Some(name)) => self.list_input(id, &name),
         (REFUSALS, Input::EditCell(key, TAKES_COLUMN, flag), _) => {
            if let Some((system, name)) = key.split_once(':') {
               self.desk.edit("Egg refusal", |project| {
                  project.set_egg_refusal(system, name, flag == "true")
               });
            }
         }
         (TRANSFER, Input::Value(rule), _) => {
            if rule != self.desk.project.transferred_eggs() {
               self
                  .desk
                  .edit("Egg transfer rule", |project| project.set_transferred_eggs(rule));
            }
         }
         _ => match id.split_once('.') {
            Some((EGG, key)) => self.set_egg(key, text),
            Some((NURSERY, part)) => self.set_nursery(part, &input),
            _ => {}
         },
      }
   }
}
