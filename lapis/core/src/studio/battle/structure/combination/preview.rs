//! What a method gives for chosen inputs, without its random parts.

use super::CombinationPanel;
use crate::battle::Kind;
use crate::battle::structure::combination::{most_inputs, parse_state, slots_of};
use crate::battle::test_saves::TestSave;
use crate::compilers::battle::combine::{CombineInput, is_item_slot};
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::studio::battle::{NONE_TEXT, choice_of, row};
use crate::studio::form::{Element, Input};

/// The choice for inputs by species and level.
const TYPED_INPUTS: &str = "(type species and levels)";

/// The levels of a typed creature, and the numbers of an item the bag can hold.
const LEVELS: (i64, i64) = (1, 100);
const HELD: (i64, i64) = (0, 999);

/// How many of an item the bag holds at first.
const HELD_START: i64 = 99;

const SAVE: &str = "preview.save";
const STATE: &str = "preview.state";

/// What the ids of the inputs and of their numbers start with.
const INPUT_PREFIX: &str = "preview.input.";
const NUMBER_PREFIX: &str = "preview.number.";

/// One input of the preview.
#[derive(Clone, Debug)]
struct Chosen {
   /// A species, a boxed creature, an item, or none.
   text: String,
   /// Its level, or how many of it the bag holds.
   number: i64,
   is_item: bool,
   choices: Vec<String>,
}

impl Default for Chosen {
   fn default() -> Self {
      Self {
         text: NONE_TEXT.to_string(),
         number: LEVELS.0,
         is_item: false,
         choices: Vec::new(),
      }
   }
}

/// The inputs of the preview and what it says.
#[derive(Debug, Default)]
pub(super) struct PreviewInput {
   saves: Vec<String>,
   /// The chosen test save; typed inputs without one.
   save: Option<String>,
   /// The boxed creatures of the chosen test save.
   boxed: Vec<Json>,
   inputs: Vec<Chosen>,
   state: String,
   text: String,
}

fn boxed_text(creature: &Json) -> String {
   let part = |key: &str| creature.get(key).map_or("None".to_string(), plain);
   let level = creature.get("level").map_or(LEVELS.0.to_string(), plain);
   format!("slot {}: {} Lv {level}", part("slot"), part("species"))
}

impl CombinationPanel {
   /// How many inputs the method takes at most.
   fn input_count(&self) -> usize {
      let most = self.method.as_ref().map_or(0, |(_, shown)| shown.most);
      usize::try_from(most)
         .unwrap_or_default()
         .min(self.preview.inputs.len())
   }

   /// Reads what the inputs can be; a chosen one stays when it still can.
   pub(super) fn read_preview_choices(&mut self) {
      let project = &self.desk.project;
      let preview = &mut self.preview;
      preview.saves = project.test_save_names();
      let is_there = |save: &String| preview.saves.contains(save);
      preview.save = preview.save.take().filter(is_there);
      let boxed = preview.save.as_ref().map(|name| {
         let save = TestSave::open(project, name);
         save.map(|save| save.boxed_entries()).unwrap_or_default()
      });
      let creatures = match &boxed {
         Some(boxed) => boxed.iter().map(boxed_text).collect(),
         None => project.names(Kind::Species),
      };
      let has_boxed = boxed.is_some();
      preview.boxed = boxed.unwrap_or_default();
      let slots = self.method.as_ref().map(|(method, _)| slots_of(method));
      let slots = slots.unwrap_or_default();
      preview
         .inputs
         .resize_with(most_inputs() as usize, Chosen::default);
      // The creatures of a test save fill the slots for creatures in order.
      let mut next = creatures.iter().filter(|_| has_boxed);

      for (at, input) in preview.inputs.iter_mut().enumerate() {
         let slot = slots.get(at).filter(|slot| is_item_slot(slot));
         let usual = if slot.is_some() { None } else { next.next() };

         if input.is_item != slot.is_some() {
            input.is_item = slot.is_some();
            input.number = if input.is_item { HELD_START } else { LEVELS.0 };
         }

         input.choices = match slot {
            Some(slot) => project.combine_item_choices(slot),
            None => creatures.clone(),
         };

         if !input.choices.contains(&input.text) {
            input.text = usual.cloned().unwrap_or(NONE_TEXT.to_string());
         }
      }
   }

   fn preview_inputs(&self) -> Vec<CombineInput> {
      let inputs = self.preview.inputs.iter().take(self.input_count());
      let read = |input: &Chosen| {
         let boxed = self.preview.boxed.iter();

         if input.is_item {
            return CombineInput::Item {
               name: input.text.clone(),
               held: Some(input.number),
            };
         }

         let mut boxed = boxed.filter(|creature| boxed_text(creature) == input.text);
         CombineInput::Record(boxed.next_back().cloned().unwrap_or_else(|| {
            Json::object([
               ("species", input.text.as_str().into()),
               ("level", input.number.into()),
            ])
         }))
      };
      inputs.filter(|input| input.text != NONE_TEXT).map(read).collect()
   }

   fn preview_text(&self, name: &str, inputs: &[CombineInput]) -> Outcome<String> {
      let state = parse_state(&self.preview.state)?;
      let preview = self.desk.project.preview_combination(name, inputs, &state)?;
      Ok(preview.text(inputs))
   }

   /// Shows what the chosen inputs give.
   pub(super) fn run_preview(&mut self) {
      let inputs = self.preview_inputs();
      self.preview.text = match self.list.chosen() {
         None => "(no method)".to_string(),
         Some(_) if inputs.is_empty() => "(choose the inputs)".to_string(),
         // While the battle data does not compile, the line of the errors says why.
         Some(name) => self
            .preview_text(name, &inputs)
            .unwrap_or_else(|refused| format!("(no preview: {})", refused.message())),
      };
   }

   pub(super) fn preview_box(&self) -> Element {
      let preview = &self.preview;
      let saves = std::iter::once(TYPED_INPUTS.to_string()).chain(preview.saves.iter().cloned());
      let save = preview.save.as_deref().unwrap_or(TYPED_INPUTS);
      let mut inputs = vec![choice_of(SAVE, "", save, saves)];

      for (at, input) in preview.inputs.iter().take(self.input_count()).enumerate() {
         let options = std::iter::once(NONE_TEXT.to_string()).chain(input.choices.iter().cloned());
         inputs.push(choice_of(&format!("{INPUT_PREFIX}{at}"), "", &input.text, options).growing());

         if input.is_item || preview.save.is_none() {
            let (range, tip) = if input.is_item {
               (HELD, "How many the bag holds")
            } else {
               (LEVELS, "Level")
            };
            let id = format!("{NUMBER_PREFIX}{at}");
            inputs.push(Element::number(id, "", input.number, range.0, range.1).with_tip(tip));
         }
      }

      Element::section(
         "preview.box",
         "Preview (the engine's mirror, no random parts)",
         true,
         vec![
            row("preview.row", inputs),
            Element::line(STATE, "", &preview.state)
               .with_hint("Context values, flags and variables (NAME=VALUE, flag.NAME=1, var.NAME=5)"),
            Element::text("preview", &preview.text),
         ],
      )
   }

   /// Takes a change of the preview's inputs. Tells whether it was one.
   pub(super) fn preview_input(&mut self, id: &str, input: &Input) -> bool {
      let text = input.text().unwrap_or_default();
      let own = |prefix: &str| id.strip_prefix(prefix)?.parse::<usize>().ok();

      if id == SAVE {
         self.preview.save = Some(text.to_string()).filter(|save| save != TYPED_INPUTS);
         self.read_preview_choices();
      } else if id == STATE {
         self.preview.state = text.to_string();
      } else if let Some(chosen) = own(INPUT_PREFIX).and_then(|at| self.preview.inputs.get_mut(at)) {
         chosen.text = text.to_string();
      } else if let Some(chosen) = own(NUMBER_PREFIX).and_then(|at| self.preview.inputs.get_mut(at)) {
         chosen.number = input.number().unwrap_or(chosen.number);
      } else {
         return false;
      }

      self.run_preview();
      true
   }
}
