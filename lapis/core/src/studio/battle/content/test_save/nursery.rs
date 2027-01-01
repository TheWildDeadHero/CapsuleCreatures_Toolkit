//! What a test save's nurseries hold.

use super::{OpenSave, boxed, follow, species_names};
use crate::battle::test_saves::{HeldCreature, MAX_LEVEL, NEW_LEVEL, TestSave, WaitingResult};
use crate::json::{Json, plain};
use crate::studio::battle::{Desk, NONE_TEXT, choice_of, chosen, row};
use crate::studio::form::{CellForm, Element, Input, Row};

const COLUMNS: [&str; 4] = ["Slot", "Species", "Level when left", "Experience gained"];

const EMPTY_SLOT: &str = "(empty)";

/// The most experience that can be typed.
const MAX_GAINED: i64 = 0x7FFF_FFFF;

/// The level of what waits.
const RESULT_LEVEL: i64 = 1;

/// The nursery shown, its chosen slot, and a creature to leave there.
pub struct Nursery {
   home: String,
   slot: i64,
   species: String,
   level: i64,
   gained: i64,
}

impl Default for Nursery {
   fn default() -> Self {
      Self {
         home: String::new(),
         slot: 0,
         species: String::new(),
         level: NEW_LEVEL,
         gained: 0,
      }
   }
}

/// The text of an entry's key, or another one when it is missing.
fn text(entry: &Json, key: &str, missing: &str) -> String {
   entry.get(key).map_or(missing.to_string(), plain)
}

/// The steps a waiting egg has left.
fn hatch_of(result: Option<&Json>) -> Option<i64> {
   result.and_then(|result| result.integer("hatch"))
}

impl Nursery {
   fn home(&self) -> Option<&str> {
      Some(self.home.as_str()).filter(|home| !home.is_empty())
   }

   fn result(&self, save: Option<&TestSave>) -> Option<Json> {
      save?.waiting_result(self.home())
   }

   /// Follows what is there.
   pub fn refresh(&mut self, desk: &Desk) {
      follow(&mut self.home, &desk.project.nursery_names());
      follow(&mut self.species, &species_names(desk));
      let slots = desk.project.nursery_slots(self.home());
      self.slot = self.slot.clamp(0, (slots - 1).max(0));
   }

   /// The slots, what waits, and the buttons.
   pub fn form(&self, desk: &Desk, save: Option<&TestSave>) -> Element {
      let project = &desk.project;
      let names = project.nursery_names();
      let slots = project.nursery_slots(self.home());
      let held = save.map(|save| save.held_creatures(self.home()));
      let held = held.unwrap_or_default();
      let in_slot = |slot: i64| held.iter().find(|entry| entry.integer("slot") == Some(slot));
      let rows = (0..slots).map(|slot| {
         let cells = match in_slot(slot) {
            Some(entry) => [
               slot.to_string(),
               text(entry, "species", "None"),
               text(entry, "level", "None"),
               text(entry, "gained", "0"),
            ],
            None => [
               slot.to_string(),
               EMPTY_SLOT.to_string(),
               String::new(),
               String::new(),
            ],
         };
         Row::new(slot.to_string(), cells)
      });
      let is_on = save.is_some() && slots > 0;
      let result = self.result(save);
      let waiting = result
         .as_ref()
         .map_or(NONE_TEXT.to_string(), |result| text(result, "species", "None"));
      let species = species_names(desk);
      let results = std::iter::once(NONE_TEXT.to_string()).chain(species.clone());
      let has_eggs = is_on && project.eggs().is_some();
      let hatch = hatch_of(result.as_ref());
      let columns = COLUMNS.map(|title| (title, CellForm::Text));
      let mut elements = Vec::new();

      if names.len() > 1 {
         elements.push(choice_of("nursery.home", "Nursery", &self.home, names));
      }

      elements.extend([
         Element::table("nursery.held", self.slot.to_string(), columns, rows.collect()).when(is_on),
         row(
            "nursery.put",
            vec![
               choice_of("nursery.species", "", &self.species, species)
                  .when(is_on)
                  .growing(),
               Element::number("nursery.level", "Level", self.level, 1, MAX_LEVEL).when(is_on),
               Element::number("nursery.gained", "Gained", self.gained, 0, MAX_GAINED).when(is_on),
               Element::button("nursery.leave", "Leave", "Leave a record in the selected slot").when(is_on),
               Element::button("nursery.take", "Take back", "Empty the selected slot")
                  .when(is_on && in_slot(self.slot).is_some()),
            ],
         ),
         row(
            "nursery.waiting",
            vec![
               choice_of("nursery.result", "Waiting result", &waiting, results)
                  .when(is_on)
                  .growing(),
               Element::check("nursery.is_egg", "Egg, steps left", hatch.is_some()).when(has_eggs),
               Element::number(
                  "nursery.hatch",
                  "",
                  hatch.unwrap_or_default(),
                  0,
                  project.highest_hatch_counter(),
               )
               .when(has_eggs && hatch.is_some()),
            ],
         ),
      ]);
      boxed("nursery", "Nursery (Structure > Nursery)", elements)
   }

   /// Takes what the user did with an element.
   pub fn input(&mut self, desk: &mut Desk, open: &OpenSave, id: &str, input: &Input) {
      let given = input.text().unwrap_or_default();
      let home = self.home.clone();
      let home = Some(home.as_str()).filter(|home| !home.is_empty());

      match id {
         "home" => self.home = given.to_string(),
         "held" => self.slot = given.parse().unwrap_or(self.slot),
         "species" => self.species = given.to_string(),
         "level" => self.level = input.number().unwrap_or(self.level),
         "gained" => self.gained = input.number().unwrap_or(self.gained),
         "leave" if !self.species.is_empty() => {
            let creature = HeldCreature {
               slot: self.slot,
               species: &self.species,
               level: self.level,
               gained: self.gained,
            };
            open.change(desk, "Nursery slot", |save| save.put_held(&creature, home));
         }
         "take" => open.change(desk, "Nursery slot", |save| save.take_held(self.slot, home)),
         "result" | "is_egg" | "hatch" => {
            let result = self.result(open.save.as_ref());
            let hatch = hatch_of(result.as_ref());
            let species = result.map(|result| text(&result, "species", "None"));
            let (species, hatch) = match id {
               "result" => (chosen(given).map(str::to_string), hatch),
               "is_egg" => (species, input.flag().then_some(hatch.unwrap_or_default())),
               _ => (species, hatch.and(input.number())),
            };
            let result = species.as_ref().map(|species| WaitingResult {
               species,
               hatch,
               level: RESULT_LEVEL,
            });
            open.change(desk, "Nursery result", |save| {
               save.set_result(result.as_ref(), home)
            });
         }
         _ => {}
      }
   }
}
