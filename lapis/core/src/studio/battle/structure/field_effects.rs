//! The panel of the field effects, which run for a number of steps or minutes.

use std::rc::Rc;

use super::named_list::{NamedList, RecordActions, used_by};
use crate::battle::BattleProject;
use crate::battle::structure::field_effects::FieldEffect;
use crate::compilers::battle::field::{MAX_EXPIRY_CHARS, MAX_LABEL_CHARS, STACKS, UNITS};
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, choice_of, column, cut};
use crate::studio::form::{Element, Input};
use crate::studio::page::Answer;

const NOTE: &str = "A field effect runs for a number of steps or minutes after an item's use_field logic or a script \
                    says `field_effect start NAME N;`. Effect logic reads it (field.effect_active(NAME), e.g. in an \
                    encounter hook); its message shows when it ends. The script compiler keeps what it has left in a \
                    permanent script variable, so the save image holds it (record the save shapes when the list \
                    changes: script save-shapes).";

/// The panel.
pub struct FieldEffectsPanel {
   desk: Desk,
   list: NamedList,
   effects: Vec<FieldEffect>,
}

impl FieldEffectsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let actions = RecordActions {
         word: "field effect",
         ask: "Name (lower case):",
         add: |project, name, place| project.add_field_effect(name, None, place),
         remove: BattleProject::remove_field_effect,
         rename: |project, old, new| {
            project.rename_field_effect(old, new)?;
            project.follow_field_effect_in_scripts(old, new);
            Ok(())
         },
         step: BattleProject::move_field_effect,
      };
      let tips = [
         "Add a field effect after the selected one",
         "Remove it (refused while logic names it)",
         "Rename it; effect logic follows",
         "",
         "",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         list: NamedList::new(actions, tips),
         effects: Vec::new(),
      }
   }

   fn chosen(&self) -> Option<&FieldEffect> {
      let name = self.list.chosen()?;
      self.effects.iter().find(|effect| effect.name == name)
   }

   fn fields(effect: &FieldEffect) -> Vec<Element> {
      let end_script = effect.end_script.as_ref();
      let end_script = end_script.map_or(String::new(), |script| format!(", expiry script {script}"));
      vec![
         Element::line("label", "Label", &effect.label),
         choice_of("unit", "Counts", &effect.unit, UNITS),
         choice_of("stack", "Started again", &effect.stack, STACKS),
         Element::line("expiry", "When it ends", &effect.expiry).with_hint("(no message)"),
         Element::check(
            "persists",
            "Survives a save (off: a loaded save starts without it)",
            effect.persists,
         ),
         Element::text(
            "script_names",
            format!("Script names: variable {}{end_script}", effect.variable),
         ),
         used_by(&effect.name, &effect.users),
      ]
   }
}

impl Panel for FieldEffectsPanel {
   fn id(&self) -> &'static str {
      "field_effects"
   }

   fn title(&self) -> String {
      "Field effects".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.list.refresh(self.desk.project.field_effect_names());
      self.effects = self.desk.project.field_effects().unwrap_or_default();
   }

   fn form(&self) -> Element {
      let fields = self.chosen().map(Self::fields).unwrap_or_default();
      let [body, buttons] = self.list.form(fields);
      let parts = vec![Element::note("note", NOTE), body, buttons, self.desk.errors()];
      column("field_effects", parts).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.list.input(&mut self.desk, id, &input) {
         return;
      }

      let (Some(effect), Input::Value(value)) = (self.chosen().cloned(), &input) else {
         return;
      };
      let name = effect.name.as_str();
      let value = &match id {
         "label" => cut(value, MAX_LABEL_CHARS),
         "expiry" => cut(value, MAX_EXPIRY_CHARS),
         _ => value.clone(),
      };
      let now = match id {
         "label" => &effect.label,
         "unit" => &effect.unit,
         "stack" => &effect.stack,
         "expiry" => &effect.expiry,
         "persists" => &effect.persists.to_string(),
         _ => return,
      };

      if value == now {
         return;
      }

      self.desk.edit("Set field effect", |project| match id {
         "label" => project.set_field_effect_label(name, value),
         "unit" => project.set_field_effect_unit(name, value),
         "stack" => project.set_field_effect_stack(name, value),
         "expiry" => project.set_field_effect_expiry(name, value),
         _ => project.set_field_effect_persists(name, input.flag()),
      });
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.list.answer(&mut self.desk, id, answer);
   }

   fn choose(&mut self, what: &str) -> bool {
      self.list.choose(what)
   }
}
