//! The creatures in a test save's boxes.

use super::{OpenSave, boxed, follow, species_names};
use crate::battle::test_saves::{NEW_LEVEL, TestSave};
use crate::studio::battle::{Desk, choice_of, row};
use crate::studio::form::{CellForm, Element, Input, Row};

const COLUMNS: [&str; 5] = ["Slot", "Box", "Species", "Level", "Egg (steps left)"];

/// The chosen creature, and one to put into the boxes.
pub struct Boxes {
   /// The chosen creature's place in the list.
   chosen: usize,
   species: String,
   level: i64,
   hatch: i64,
}

impl Default for Boxes {
   fn default() -> Self {
      Self {
         chosen: 0,
         species: String::new(),
         level: NEW_LEVEL,
         hatch: 0,
      }
   }
}

impl Boxes {
   /// Follows what is there.
   pub fn refresh(&mut self, desk: &Desk, save: Option<&TestSave>) {
      let count = save.map_or(0, |save| save.boxed_creatures().len());
      self.chosen = self.chosen.min(count.saturating_sub(1));
      follow(&mut self.species, &species_names(desk));
      self.level = self.level.clamp(1, desk.project.highest_boxed_level().max(1));
      self.hatch = self.hatch.clamp(0, desk.project.highest_hatch_counter());
   }

   /// The box that is open, the creatures, and the buttons.
   pub fn form(&self, desk: &Desk, save: Option<&TestSave>) -> Element {
      let project = &desk.project;
      let storage = project.storage();
      let names = storage.box_names();
      let size = storage.size.as_integer().unwrap_or_default();
      let creatures = save.map(TestSave::boxed_creatures).unwrap_or_default();
      let rows = creatures.iter().enumerate().map(|(at, creature)| {
         let own_box = creature.slot.checked_div(size).unwrap_or_default();
         let name = usize::try_from(own_box).ok().and_then(|own| names.get(own));
         let cells = [
            creature.slot.to_string(),
            name.cloned().unwrap_or_else(|| own_box.to_string()),
            creature.species.clone(),
            creature.level.to_string(),
            creature.hatch.map_or(String::new(), |steps| steps.to_string()),
         ];
         Row::new(at.to_string(), cells)
      });
      let rows: Vec<Row> = rows.collect();
      let is_on = save.is_some() && !names.is_empty();
      let has_chosen = is_on && !rows.is_empty();
      let has_eggs = is_on && project.eggs().is_some();
      let current = save.map_or(0, TestSave::current_box);
      let names = names.into_iter().enumerate();
      let names = names.map(|(at, name)| (at.to_string(), name));
      let button = |id: &str, label: &str, tip: &str| Element::button(id, label, tip);
      let hatch = project.highest_hatch_counter();
      let put = vec![
         choice_of("box.species", "", &self.species, species_names(desk))
            .when(is_on)
            .growing(),
         Element::number("box.level", "Level", self.level, 1, project.highest_boxed_level()).when(is_on),
         button(
            "box.put",
            "Box",
            "Put a creature into the current box (else the first free slot)",
         )
         .when(is_on && !self.species.is_empty()),
         button("box.take", "Unbox", "Take the selected creature out").when(has_chosen),
         Element::number("box.hatch", "Steps left", self.hatch, 0, hatch).when(has_eggs),
         button(
            "box.egg",
            "Egg",
            "Make the selected creature an egg with these steps left",
         )
         .when(has_eggs && has_chosen),
         button("box.not_egg", "Not egg", "The selected egg is a creature again")
            .when(has_eggs && has_chosen),
      ];
      let columns = COLUMNS.map(|title| (title, CellForm::Text));
      boxed(
         "boxes",
         "Boxes",
         vec![
            Element::choice("box.current", "Current box", current.to_string(), names).when(is_on),
            Element::table("box.creatures", self.chosen.to_string(), columns, rows).when(is_on),
            row("box.buttons", put),
         ],
      )
   }

   /// Takes what the user did with an element.
   pub fn input(&mut self, desk: &mut Desk, open: &OpenSave, id: &str, input: &Input) {
      let text = input.text().unwrap_or_default();
      let creatures = open.save.as_ref().map(TestSave::boxed_creatures);
      let creatures = creatures.unwrap_or_default();
      let slot = creatures.get(self.chosen).map(|creature| creature.slot);

      match (id, slot) {
         ("current", _) => {
            if let Ok(chosen) = text.parse() {
               open.change(desk, "Current box", |save| save.set_current_box(chosen));
            }
         }
         ("creatures", _) => self.chosen = text.parse().unwrap_or(self.chosen),
         ("species", _) => self.species = text.to_string(),
         ("level", _) => self.level = input.number().unwrap_or(self.level),
         ("hatch", _) => self.hatch = input.number().unwrap_or(self.hatch),
         ("put", _) if !self.species.is_empty() => {
            open.change(desk, "Box creature", |save| {
               save.put_creature(&self.species, self.level, None)
            });
         }
         ("take", Some(slot)) => {
            open.change(desk, "Unbox creature", |save| save.remove_creature(slot));
         }
         ("egg", Some(slot)) => {
            let steps = Some(self.hatch);
            open.change(desk, "Boxed egg", |save| save.set_boxed_hatch(slot, steps));
         }
         ("not_egg", Some(slot)) => {
            open.change(desk, "Boxed egg", |save| save.set_boxed_hatch(slot, None));
         }
         _ => {}
      }
   }
}
