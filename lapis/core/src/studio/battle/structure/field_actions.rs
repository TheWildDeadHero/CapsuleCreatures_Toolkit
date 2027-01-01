//! The panel of the field actions: moves used outside of battles.

use std::collections::HashMap;
use std::rc::Rc;

use super::named_list::{NamedList, RecordActions};
use crate::battle::BattleProject;
use crate::battle::structure::field_actions::{FieldAction, MENU_TARGET};
use crate::compilers::battle::field::{
   ACTION_MEMBER_VARIABLE, FIELD_ACTIONS_KEY, MAX_LABEL_CHARS, MAX_PROMPT_CHARS, TARGET_KINDS,
};
use crate::error::Outcome;
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, choice_of, column, cut, row};
use crate::studio::form::{Element, Input};
use crate::studio::page::{Answer, Ask};

const NOTE: &str = "A field action is a move used outside battle. When the walker faces its target (water, a bush) the \
                    first party member its requirement holds for uses it: it asks first if it asks, then runs its \
                    script (the member's party slot in field_action_member). Menu actions (a map tag, or none) are \
                    used from the party menu. Requirements read the member (level, knows.MOVE, passive == \
                    passive.NAME, species.FIELD) and the game state (flag.NAME, var.NAME: a badge, a story step).";

/// How a line of text shows the end of a line.
const LINE_BREAK: &str = "\\n";

/// The most letters a question can be typed with: a line break is two of them.
const MAX_TYPED_PROMPT: usize = MAX_PROMPT_CHARS + MAX_PROMPT_CHARS / LINE_BREAK.len();

/// What the check of a requirement says when nothing is wrong.
const CHECK_OK: &str = "The engine takes it.";

/// The question for a new action's name and script.
const ASK_ACTION: &str = "add_action";

/// The question for what an action is used on.
const ASK_TARGET: &str = "ask_target";

const REQUIRES: &str = "requires";
const REQUIRES_HINT: &str = "(none: any member), e.g. knows.tide_slam && flag.badge_1";

/// The panel.
pub struct FieldActionsPanel {
   desk: Desk,
   list: NamedList,
   actions: Vec<FieldAction>,
   /// The words a requirement can have.
   words: Vec<String>,
   scripts: Vec<String>,
   /// What the chosen action's target can be called.
   targets: Vec<String>,
   /// The actions eggs may use.
   egg_actions: Vec<String>,
   /// The requirement as typed, until it is applied.
   typed: Option<String>,
   /// The kind of target a name is asked for.
   typed_kind: Option<String>,
   /// What the engine says about it.
   verdict: String,
   party: String,
   preview: String,
}

impl FieldActionsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let actions = RecordActions {
         word: "field action",
         ask: "Name (lower case):",
         add: |project, name, place| project.add_field_action(name, "", (MENU_TARGET, None), place),
         remove: BattleProject::remove_field_action,
         rename: |project, old, new| {
            project.rename_field_action(old, new)?;
            project.follow_field_action_in_scripts(old, new);
            Ok(())
         },
         step: BattleProject::move_field_action,
      };
      let tips = [
         "Add a field action after the selected one",
         "Remove it",
         "Rename it; the game's scripts follow",
         "",
         "",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         list: NamedList::new(actions, tips),
         actions: Vec::new(),
         words: Vec::new(),
         scripts: Vec::new(),
         targets: Vec::new(),
         egg_actions: Vec::new(),
         typed: None,
         typed_kind: None,
         verdict: String::new(),
         party: String::new(),
         preview: String::new(),
      }
   }

   fn chosen(&self) -> Option<&FieldAction> {
      let name = self.list.chosen()?;
      self.actions.iter().find(|action| action.name == name)
   }

   fn forget_typed(&mut self) {
      self.typed = None;
      self.verdict.clear();
   }

   fn show_targets(&mut self) {
      let kind = self.chosen().map(|action| action.target.clone());
      let kind = kind.unwrap_or(MENU_TARGET.to_string());
      self.targets = self.desk.project.target_choices(&kind);
   }

   fn show_preview(&mut self) {
      if self.party.is_empty() {
         self.preview = "(no parties)".to_string();
         return;
      }

      let project = &self.desk.project;
      let members = || {
         let party = project.party_records(&self.party)?;
         let found = project.field_action_members(&party, &HashMap::new())?;
         let line = |(name, slot): (String, Option<usize>)| match slot {
            Some(slot) => {
               let species = party[slot].text("species").unwrap_or_default();
               format!("{name}: member {slot} ({species})")
            }
            None => format!("{name}: nobody"),
         };
         Ok(found.into_iter().map(line).collect::<Vec<_>>().join("\n"))
      };
      let members: Outcome<String> = members();
      self.preview = match members {
         Ok(text) if text.is_empty() => "(no field actions)".to_string(),
         Ok(text) => text,
         Err(problem) => format!("(no preview: {})", problem.message()),
      };
   }

   fn fields(&self, action: &FieldAction) -> Vec<Element> {
      let requires = self.typed.as_ref().unwrap_or(&action.requires);
      let question = action.ask_script.as_ref();
      let question = question.map_or(String::new(), |script| format!(", question script {script}"));
      let eggs = self.egg_actions.contains(&action.name);
      vec![
         Element::line("label", "Label", &action.label),
         row(
            "requires.row",
            vec![
               Element::line(REQUIRES, "Requires", requires)
                  .with_hint(REQUIRES_HINT)
                  .suggesting(self.words.iter())
                  .taking_enter()
                  .growing(),
               Element::button("check", "Check", "The engine's checks; nothing changes"),
               Element::button("apply", "Apply", "State the requirement"),
            ],
         ),
         Element::note("verdict", &self.verdict),
         row(
            "target.row",
            vec![
               choice_of("target", "Used on", &action.target, TARGET_KINDS),
               Element::line("target_name", "", &action.target_name)
                  .suggesting(self.targets.iter())
                  .when(action.target != MENU_TARGET)
                  .growing(),
            ],
         ),
         Element::check("ask", "Asks first (yes / no), then runs the script", action.asks),
         Element::check("eggs", "Eggs may use it", eggs),
         Element::line("prompt", "Question", action.prompt.replace('\n', LINE_BREAK)).when(action.asks),
         Element::line("script", "Runs", &action.script).suggesting(self.scripts.iter()),
         Element::text(
            "script_names",
            format!("Script names: member variable {ACTION_MEMBER_VARIABLE}{question}"),
         ),
      ]
   }

   fn preview_box(&self) -> Element {
      let title = "Who uses each action (one of the battle's parties, no game state)";
      let parties = self.desk.project.party_names();
      Element::section(
         "preview",
         title,
         true,
         vec![
            choice_of("party", "", &self.party, parties),
            Element::text("members", &self.preview),
         ],
      )
   }

   fn set(&mut self, change: impl FnOnce(&BattleProject) -> Outcome<()>) {
      self.desk.edit("Set field action", |project| change(project));
   }

   /// Asks the engine about the requirement as typed. Tells whether it takes it.
   fn check(&mut self, action: &FieldAction) -> bool {
      let text = self.typed.as_ref().unwrap_or(&action.requires);
      let problem = self.desk.project.requirement_problem(&action.name, text);
      let is_fine = problem.is_none();
      self.verdict = problem.unwrap_or(CHECK_OK.to_string());
      is_fine
   }

   /// States the requirement as typed, if the engine takes it.
   fn apply_requirement(&mut self, action: &FieldAction) {
      if self.check(action) {
         let text = self.typed.take().unwrap_or(action.requires.clone());
         self.set(|project| project.set_field_action_requirement(&action.name, &text));
      }
   }

   /// Chooses a kind of target: menus need no name, the others take the first there is.
   fn set_target_kind(&mut self, name: &str, kind: &str) {
      let first = self.desk.project.target_choices(kind).into_iter().next();

      if kind != MENU_TARGET && first.is_none() {
         self
            .desk
            .ask_name(ASK_TARGET, "Field action target", "Used on:", "");
         self.typed_kind = Some(kind.to_string());
         return;
      }

      self.set(|project| project.set_field_action_target(name, kind, first.as_deref()));
   }
}

impl Panel for FieldActionsPanel {
   fn id(&self) -> &'static str {
      "field_actions"
   }

   fn title(&self) -> String {
      "Field actions".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let project = Rc::clone(&self.desk.project);
      let before = self.list.chosen().map(str::to_string);
      self.list.refresh(project.field_action_names());

      if self.list.chosen() != before.as_deref() {
         self.forget_typed();
      }

      self.actions = project.field_actions();
      let names = project.game_script_names();
      self.words = project.requirement_words(&names);
      self.scripts = names.scripts.clone();
      let refusals = project.egg_refusals().into_iter();
      let taking = refusals.filter(|own| own.system == FIELD_ACTIONS_KEY && own.takes_eggs);
      self.egg_actions = taking.map(|own| own.name).collect();
      let parties = project.party_names();

      if !parties.contains(&self.party) {
         self.party = parties.into_iter().next().unwrap_or_default();
      }

      self.show_targets();
      self.show_preview();
   }

   fn form(&self) -> Element {
      let mut fields = self
         .chosen()
         .map(|action| self.fields(action))
         .unwrap_or_default();
      fields.push(self.preview_box());
      let [body, buttons] = self.list.form(fields);
      let parts = vec![Element::note("note", NOTE), body, buttons, self.desk.errors()];
      column("field_actions", parts).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      if id == "add" {
         let first = self.scripts.first().map(String::as_str).unwrap_or_default();
         let elements = vec![
            Element::line("name", "Name (lower case):", ""),
            Element::line("script", "Script it runs:", first).suggesting(self.scripts.iter()),
         ];
         self
            .desk
            .ask(Ask::form(ASK_ACTION, "Add field action", "OK", elements));
         return;
      }

      if self.list.input(&mut self.desk, id, &input) {
         if matches!(input, Input::Value(_)) {
            self.forget_typed();
            self.show_targets();
         }

         return;
      }

      if let ("party", Input::Value(party)) = (id, &input) {
         self.party.clone_from(party);
         self.show_preview();
         return;
      }

      let Some(action) = self.chosen().cloned() else {
         return;
      };
      let name = action.name.as_str();
      let value = input.text().unwrap_or_default();

      match id {
         REQUIRES if input == Input::Enter => self.apply_requirement(&action),
         REQUIRES => {
            self.typed = Some(value.to_string());
            self.verdict.clear();
         }
         "check" => {
            self.check(&action);
         }
         "apply" => self.apply_requirement(&action),
         "label" => {
            let label = cut(value, MAX_LABEL_CHARS);

            if label != action.label {
               self.set(|project| project.set_field_action_label(name, &label));
            }
         }
         "target" if value != action.target => self.set_target_kind(name, value),
         "target_name" => {
            let target = value.trim();

            if !target.is_empty() && target != action.target_name {
               self.set(|project| project.set_field_action_target(name, &action.target, Some(target)));
            }
         }
         "ask" => self.set(|project| project.set_field_action_asks(name, input.flag())),
         "eggs" => {
            self.set(|project| project.set_egg_refusal(FIELD_ACTIONS_KEY, name, input.flag()));
         }
         "prompt" => {
            let prompt = cut(value, MAX_TYPED_PROMPT).replace(LINE_BREAK, "\n");

            if prompt != action.prompt {
               self.set(|project| project.set_field_action_prompt(name, &prompt));
            }
         }
         "script" => {
            let script = value.trim();

            if !script.is_empty() && script != action.script {
               self.set(|project| project.set_field_action_script(name, script));
            }
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      match id {
         ASK_ACTION => {
            let name = answer.value("name").unwrap_or_default();
            let script = answer.value("script").unwrap_or_default();
            self.list.add_with(&mut self.desk, name, |project, name, place| {
               project.add_field_action(name, script, (MENU_TARGET, None), place)
            });
         }
         ASK_TARGET => {
            let (kind, action) = (self.typed_kind.take(), self.list.chosen().map(str::to_string));

            if let (Some(kind), Some(action), Some(target)) = (kind, action, answer.value("name")) {
               self.set(|project| project.set_field_action_target(&action, &kind, Some(target)));
            }
         }
         _ => self.list.answer(&mut self.desk, id, answer),
      }
   }

   fn choose(&mut self, what: &str) -> bool {
      let is_there = self.list.choose(what);

      if is_there {
         self.forget_typed();
         self.show_targets();
      }

      is_there
   }
}
