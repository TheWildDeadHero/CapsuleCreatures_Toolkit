//! The panel of the messages a battle says: the engine's and the battle's own.

use std::rc::Rc;

use crate::battle::messages::{MessageKind, MessageRow, most_game_messages};
use crate::studio::battle::{BattleSession, Desk, Panel, choice_of, column, row};
use crate::studio::form::{CellForm, Element, Input, Row, Tone};
use crate::studio::page::Answer;

const NOTE: &str = "The engine says its required messages; an optional one is said only where the data names it (add \
                    it to give its text). A message of the battle's own (a lower-case key) comes after the engine's: \
                    effect logic says it (say KEY), tiers and condition texts name it. Type a text to set it; type a \
                    key of the battle's own to rename it (its uses follow).";

/// What the cells of a message without a text or an id show.
const ABSENT_TEXT: &str = "-";

/// The columns whose cells can be edited: the key of an own message, and the text of one that is given.
const KEY_COLUMN: usize = 1;
const TEXT_COLUMN: usize = 4;

/// The column of what is wrong with a text.
const PROBLEM_COLUMN: usize = 5;

/// The panel.
pub struct MessagesPanel {
   desk: Desk,
   chosen: String,
   /// The optional message to add.
   optional: String,
}

impl MessagesPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::new(session),
         chosen: String::new(),
         optional: String::new(),
      }
   }

   fn row_of(&self, message: &MessageRow) -> Row {
      let id = message.id.map_or(ABSENT_TEXT.to_string(), |id| id.to_string());
      let arguments: Vec<String> = message
         .arguments
         .iter()
         .map(|argument| format!("{{{argument}}}"))
         .collect();
      let problem = message
         .text
         .as_ref()
         .and_then(|text| self.desk.project.message_problem(&message.key, text));
      let text = message.text.as_ref().map(crate::json::plain);
      let tone = match (&text, &problem) {
         (None, _) => Tone::Faint,
         (_, Some(_)) => Tone::Problem,
         _ => Tone::Plain,
      };
      let is_own = message.kind == MessageKind::Game;
      let has_text = text.is_some();
      let typed = [(KEY_COLUMN, is_own), (TEXT_COLUMN, has_text)];
      let row = Row::new(
         &message.key,
         [
            id,
            message.key.clone(),
            message.kind.word().to_string(),
            arguments.join(" "),
            text.unwrap_or(ABSENT_TEXT.to_string()),
            problem.clone().unwrap_or_default(),
         ],
      )
      .toned(tone)
      .with_cell_tip(PROBLEM_COLUMN, problem.unwrap_or_default());
      typed
         .into_iter()
         .filter(|(_, is_typed)| *is_typed)
         .fold(row, |row, (column, _)| row.with_cell_form(column, CellForm::Edit))
   }

   /// What names the chosen message.
   fn users_text(&self) -> String {
      let key = &self.chosen;

      if key.is_empty() {
         return String::new();
      }

      let users = match self.desk.project.message_users(key) {
         Ok(users) => users,
         Err(problem) => return format!("{key}: {problem}"),
      };
      let said = match MessageKind::of(key) {
         MessageKind::Required => "the engine says it",
         MessageKind::Optional => "the engine says it where the data names it",
         MessageKind::Game => "a message of the battle's own",
      };
      let named = if users.is_empty() {
         "nothing in the data or logic".to_string()
      } else {
         users.join(", ")
      };
      format!("{key} ({said}) is named by: {named}")
   }

   fn set_text(&mut self, key: &str, text: &str) {
      let given = self.desk.project.message(key);

      if given.is_some_and(|given| given.as_text() != Some(text)) {
         self
            .desk
            .edit("Set message", |project| project.set_message(key, text));
      }
   }

   fn rename(&mut self, old: &str, new: &str) {
      let new = new.trim();

      if new.is_empty() || new == old {
         return;
      }

      let done = self
         .desk
         .edit("Rename message", |project| project.rename_message(old, new));

      if done.is_some() {
         self.chosen = new.to_string();
      }
   }

   fn add(&mut self, key: &str) {
      let added = self
         .desk
         .edit("Add message", |project| project.add_message(key, None));
      self.chosen = added.unwrap_or(std::mem::take(&mut self.chosen));
   }
}

impl Panel for MessagesPanel {
   fn id(&self) -> &'static str {
      "messages"
   }

   fn title(&self) -> String {
      "Messages".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let messages = self.desk.project.messages();

      if !messages.iter().any(|message| message.key == self.chosen) {
         self.chosen = messages
            .first()
            .map(|message| message.key.clone())
            .unwrap_or_default();
      }

      let absent = self.desk.project.absent_messages();

      if !absent.contains(&self.optional.as_str()) {
         self.optional = absent.first().map(ToString::to_string).unwrap_or_default();
      }
   }

   fn form(&self) -> Element {
      let project = &self.desk.project;
      let messages = project.messages();
      let (own, most) = (project.game_messages().len(), most_game_messages());
      let budget = format!("{own} of at most {most} messages of the battle's own");
      let columns = [
         ("Id", CellForm::Text),
         ("Key", CellForm::Text),
         ("Kind", CellForm::Text),
         ("Takes", CellForm::Text),
         ("Text", CellForm::Text),
         ("Engine says", CellForm::Text),
      ];
      let rows = messages.iter().map(|message| self.row_of(message)).collect();
      let kind = MessageKind::of(&self.chosen);
      let is_given = project.has_message(&self.chosen);
      let absent = project.absent_messages();
      let has_absent = !absent.is_empty();
      let buttons = vec![
         Element::button(
            "add",
            "Add message...",
            "Declare a message of the battle's own (a lower-case key; the next message id)",
         ),
         Element::button(
            "remove",
            "Remove",
            "Remove the selected message (not a required one, nor one still named)",
         )
         .when(is_given && kind != MessageKind::Required),
         Element::button(
            "rename",
            "Rename...",
            "Rename the selected message of the battle's own; its uses follow",
         )
         .when(is_given && kind == MessageKind::Game),
         choice_of("optional", "", &self.optional, absent).when(has_absent),
         Element::button(
            "add_optional",
            "Add optional",
            "Give the chosen optional engine message its text",
         )
         .when(has_absent),
      ];
      column(
         "messages",
         vec![
            Element::note("note", NOTE),
            if own <= most {
               Element::text("budget", budget)
            } else {
               Element::problem("budget", budget)
            },
            Element::table("table", &self.chosen, columns, rows).growing(),
            row("buttons", buttons),
            Element::text("used_by", self.users_text()),
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id, &input) {
         ("table", Input::Value(key)) => self.chosen = key.clone(),
         ("table", Input::EditCell(key, TEXT_COLUMN, text)) => self.set_text(key, text),
         ("table", Input::EditCell(key, KEY_COLUMN, new)) if MessageKind::of(key) == MessageKind::Game => {
            self.rename(key, new);
         }
         ("optional", Input::Value(key)) => self.optional = key.clone(),
         ("add", _) => self
            .desk
            .ask_name("add", "Add message", "Key (a lower-case identifier):", ""),
         ("add_optional", _) if !self.optional.is_empty() => self.add(&self.optional.clone()),
         ("remove", _) => {
            let key = self.chosen.clone();
            self
               .desk
               .edit("Remove message", |project| project.remove_message(&key));
         }
         ("rename", _) => {
            let key = self.chosen.clone();
            self.desk.ask_name("rename", "Rename message", "New key:", &key);
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      match (id, answer.value("name")) {
         ("add", Some(key)) => self.add(key),
         ("rename", Some(new)) => self.rename(&self.chosen.clone(), new),
         _ => {}
      }
   }

   fn choose(&mut self, what: &str) -> bool {
      self.chosen = what.to_string();
      self
         .desk
         .project
         .messages()
         .iter()
         .any(|message| message.key == what)
   }
}
