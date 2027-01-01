//! The panel of the step effects: what happens to the party every few steps.

use std::rc::Rc;

use super::named_table::{NamedTable, TableAction};
use crate::battle::BattleProject;
use crate::battle::effect_owners::owner_reference;
use crate::battle::structure::step_effects::{NEW_EVERY, StepEffect, StepHandler};
use crate::compilers::battle::field::{
   DAMAGE_RULES, MAX_EVERY, MAX_LABEL_CHARS, STEP_MEMBER_VARIABLE, STEP_MOMENTS, STEP_OUTCOME_VARIABLE,
};
use crate::error::Outcome;
use crate::studio::battle::{
   BattleSession, Desk, LIST_WIDTH, Manifest, NONE_TEXT, Panel, choice_of, chosen, column, cut, row,
};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::page::Answer;

const NOTE: &str = "Every N steps of the walker a step effect runs the `on steps` handlers on each party member: the \
                    game's global rules, then the member's status, passive and held item (`field.step_effect == NAME` \
                    tells the effects apart). The logic is the rule: hit points through the member's resource \
                    (holder.resource(hp) -= 1), a role growing, a counter running down. The damage rule decides a \
                    member the run took to 0. The counter is a permanent script variable, so the save image holds it \
                    (record the save shapes when the list changes: script save-shapes).";

const LIST: &str = "effects";
const HANDLERS: &str = "handlers";

/// What the choice of a moment's message begins with.
const MESSAGE: &str = "message";

/// The question for a new effect's name.
const ASK_NAME: &str = "add.name";

/// The panel.
pub struct StepEffectsPanel {
   desk: Desk,
   table: NamedTable,
   effects: Vec<StepEffect>,
   handlers: Vec<StepHandler>,
   /// The chosen handler.
   handler: String,
   /// The edits all this was read after.
   read: Option<Vec<u64>>,
}

impl StepEffectsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let tips = [
         "Add a step effect after the selected one",
         "Remove it (refused while logic names it)",
         "Rename it; effect logic follows",
         "",
         "",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         table: NamedTable::new("step effect", tips),
         effects: Vec::new(),
         handlers: Vec::new(),
         handler: String::new(),
         read: None,
      }
   }

   fn effect(&self) -> Option<&StepEffect> {
      let name = self.table.chosen()?;
      self.effects.iter().find(|effect| effect.name == name)
   }

   fn fields(&self) -> Vec<Element> {
      let effect = self.effect();
      let is_there = effect.is_some();
      let with_none = |names: Vec<String>| {
         let none = std::iter::once(NONE_TEXT.to_string());
         none.chain(names).collect::<Vec<_>>()
      };
      let messages = with_none(self.desk.project.message_keys());
      let scripts = with_none(self.desk.project.game_script_names().scripts.clone());
      let label = effect.map_or("", |effect| &effect.label);
      let every = effect.map_or(NEW_EVERY, |effect| effect.every);
      let damage = effect.map_or(DAMAGE_RULES[0], |effect| &effect.damage);
      let mut elements = vec![
         Element::line("label", "Label", label).when(is_there),
         Element::number("every", "Runs every", every, 1, MAX_EVERY)
            .in_unit(" steps")
            .when(is_there),
         choice_of("damage", "At 0 hit points", damage, DAMAGE_RULES).when(is_there),
      ];
      elements.extend(STEP_MOMENTS.map(|moment| {
         let given = effect.and_then(|effect| effect.messages.iter().find(|(own, _)| own == moment));
         let key = given.map_or(NONE_TEXT, |(_, key)| key);
         choice_of(
            &format!("{MESSAGE}.{moment}"),
            &format!("Message: {moment}"),
            key,
            messages.clone(),
         )
         .when(is_there)
      }));
      let script = effect.and_then(|effect| effect.script.as_deref());
      let script = script.unwrap_or(NONE_TEXT);
      elements.push(choice_of("script", "Script after a run", script, scripts).when(is_there));

      if let Some(effect) = effect {
         let users = if effect.users.is_empty() {
            "nothing".to_string()
         } else {
            effect.users.join(", ")
         };
         let counter = format!(
            "Counter: variable {} (0 to {}); the script reads {STEP_MEMBER_VARIABLE} and {STEP_OUTCOME_VARIABLE}",
            effect.variable,
            effect.every.max(1) - 1
         );
         elements.extend([
            Element::text("counter", counter),
            Element::text("used", format!("{} is used by: {users}", effect.name)),
         ]);
      }

      elements
   }

   fn handler_table(&self) -> Element {
      let columns = [("Owner", CellForm::Text), ("Source", CellForm::Text)];
      let shown = |handler: &StepHandler| {
         let owner = format!("{} {}", handler.kind, handler.name);
         let key = owner_reference(&handler.kind, &handler.name);
         Row::new(key, [owner, handler.file.clone()])
      };
      let rows = self.handlers.iter().map(shown).collect();
      Element::table(HANDLERS, &self.handler, columns, rows).growing()
   }

   /// Changes the chosen effect.
   fn set(&mut self, change: impl FnOnce(&BattleProject, &str) -> Outcome<()>) {
      if let Some(name) = self.table.chosen().map(str::to_string) {
         self
            .desk
            .edit("Set step effect", |project| change(project, &name));
      }
   }

   fn act(&mut self, action: TableAction) {
      match action {
         TableAction::Add => self
            .desk
            .ask_name(ASK_NAME, "Add step effect", "Name (lower case):", ""),
         TableAction::Remove(name) => {
            self
               .desk
               .edit("Remove step effect", |project| project.remove_step_effect(&name));
         }
         TableAction::Rename(old, new) => {
            let renamed = self.desk.edit("Rename step effect", |project| {
               project.rename_step_effect(&old, &new)?;
               project.follow_step_effect_in_scripts(&old, &new);
               Ok(())
            });

            if renamed.is_some() {
               self.table.choose(new);
            }
         }
         TableAction::Move(name, distance) => {
            self.desk.edit("Move step effect", |project| {
               project.move_step_effect(&name, distance)
            });
         }
      }
   }
}

impl Panel for StepEffectsPanel {
   fn id(&self) -> &'static str {
      "step_effects"
   }

   fn title(&self) -> String {
      "Step effects".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let revisions = self.desk.revisions();

      if self.read.as_ref() != Some(&revisions) {
         self.read = Some(revisions);
         let project = &self.desk.project;
         // Logic that is being typed may not parse: the tables are full again when it does.
         self.effects = project.step_effect_rows().unwrap_or_default();
         self.handlers = project.step_handlers().unwrap_or_default();
      }

      self.table.follow(&self.desk.project.step_effect_names());
   }

   fn form(&self) -> Element {
      let names = self.desk.project.step_effect_names().into_iter();
      let rows = names.map(|name| Row::new(&name, [&name])).collect();
      let list = Element::rows(LIST, self.table.chosen_text(), rows);
      let mut details = self.fields();
      details.extend([
         Element::text("handlers.title", "Logic running on steps, in the engine's order"),
         self.handler_table(),
      ]);
      let body = Element::group(
         Kind::Split,
         "body",
         vec![list.wide(LIST_WIDTH), column("details", details).growing()],
      );
      let logic = Element::button("logic", "Logic...", "Show the selected owner on Logic > Effects");
      column(
         "step_effects",
         vec![
            Element::note("note", NOTE),
            body.growing(),
            row(
               "actions",
               vec![self.table.buttons(), logic.when(!self.handler.is_empty())],
            ),
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = input.text().unwrap_or_default().to_string();

      match id {
         "label" => self.set(|project, name| project.set_step_label(name, &cut(&text, MAX_LABEL_CHARS))),
         "every" => {
            if let Some(every) = input.number() {
               self.set(|project, name| project.set_step_every(name, every));
            }
         }
         "damage" => self.set(|project, name| project.set_step_damage(name, &text)),
         "script" => {
            let script = chosen(&text).unwrap_or_default();
            self.set(|project, name| project.set_step_script(name, script));
         }
         HANDLERS => self.handler = text,
         "logic" => self.desk.open_logic(&self.handler),
         _ => {
            if let Some((MESSAGE, moment)) = id.split_once('.') {
               self.set(|project, name| project.set_step_message(name, moment, chosen(&text)));
            } else if let Some(action) = self.table.input(&mut self.desk, LIST, id, &input) {
               self.act(action);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if id == ASK_NAME {
         let name = answer.value("name").unwrap_or_default();
         let place = self.table.place_after(&self.desk.project.step_effect_names());
         let added = self.desk.edit("Add step effect", |project| {
            project.add_step_effect(name, NEW_EVERY, place)
         });

         if let Some(name) = added {
            self.table.choose(name);
         }
      } else if let Some(action) = self.table.answer(id, answer) {
         self.act(action);
      }
   }
}
