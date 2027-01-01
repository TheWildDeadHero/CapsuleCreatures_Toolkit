//! New battle data: a template, the parts of it to copy, and the folder they go in.

use std::path::PathBuf;

use super::desk::{column, row};
use crate::battle::data_templates::{Found, PARTS, Template, discover, start_battle};
use crate::plugins::battle_templates;
use crate::studio::form::{Element, Input, Kind, Row};

/// The template chosen first.
const FIRST_CHOICE: &str = "starter";

/// Starts the ids of the check boxes of the parts.
const PART: &str = "new.part.";

/// Width the list of templates starts with, in pixels.
const LIST_WIDTH: i32 = 280;

/// What an input of the form asks its page to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewDeed {
   /// Only the form changed.
   Changed,
   /// Asks for the folder.
   Browse,
   /// Goes back without new data.
   Cancel,
   /// Opens the new battle data.
   Open(PathBuf),
}

/// The form.
pub struct NewForm {
   found: Found,
   chosen: usize,
   /// Which of [`PARTS`] are ticked.
   ticked: [bool; PARTS.len()],
   /// The folder the battle data goes in.
   pub folder: String,
   message: String,
}

impl NewForm {
   /// The form with every template there is.
   pub fn new(folder: String) -> Self {
      let found = discover(&battle_templates());
      let first = found
         .templates
         .iter()
         .position(|template| template.id == FIRST_CHOICE);
      Self {
         message: found.problems.join("\n"),
         chosen: first.unwrap_or_default(),
         ticked: [true; PARTS.len()],
         found,
         folder,
      }
   }

   fn template(&self) -> Option<&Template> {
      self.found.templates.get(self.chosen)
   }

   /// What it shows.
   pub fn form(&self) -> Element {
      let rows = self.found.templates.iter().enumerate();
      let rows = rows.map(|(at, template)| Row::new(at.to_string(), [template.label()]));
      let list = Element::rows("new.templates", self.chosen.to_string(), rows.collect())
         .growing()
         .wide(LIST_WIDTH);
      let split = Element::group(
         Kind::Split,
         "new.split",
         vec![list, column("new.about", self.description()).growing()],
      );
      let has_part = |part: &str| {
         let parts = self.template().map(|template| &template.parts);
         parts.is_some_and(|parts| parts.iter().any(|(own, _)| *own == part))
      };
      let parts = PARTS.iter().zip(self.ticked).map(|(part, ticked)| {
         let label = capitalized(part);
         Element::check(format!("{PART}{part}"), label, ticked).when(has_part(part))
      });
      let parts = std::iter::once(Element::text("new.parts_title", "Parts")).chain(parts);
      let folder = Element::line("new.folder", "Folder", &self.folder)
         .with_tip("the folder the battle data goes in")
         .growing();
      let browse = Element::button("new.browse", "Browse...", "Pick the folder");
      let buttons = vec![
         Element::button("new.create", "Create", "").when(self.template().is_some()),
         Element::button("new.cancel", "Cancel", ""),
      ];
      column(
         "new",
         vec![
            Element::heading("new.title", "New battle data"),
            split.growing(),
            row("new.parts", parts.collect()),
            row("new.where", vec![folder, browse]),
            Element::problem("new.message", &self.message),
            row("new.buttons", buttons),
         ],
      )
      .growing()
   }

   fn description(&self) -> Vec<Element> {
      let Some(template) = self.template() else {
         return vec![Element::text("new.none", "No templates found.")];
      };
      let origin = template.origin.text();
      let mut lines = vec![
         Element::heading("new.name", &template.name),
         Element::text("new.origin", format!("{origin}, version {}", template.version)),
      ];

      if !template.description.is_empty() {
         lines.push(Element::text("new.description", &template.description));
      }

      let files = template.parts.iter();
      lines.extend(files.map(|(part, files)| {
         Element::text(
            format!("new.files.{part}"),
            format!("{part}: {}", files.join(", ")),
         )
      }));
      lines
   }

   /// Takes what the user did.
   pub fn input(&mut self, id: &str, input: &Input) -> NewDeed {
      match id {
         "new.templates" => {
            let chosen = input.text().and_then(|key| key.parse().ok());
            self.chosen = chosen.unwrap_or(self.chosen);
         }
         "new.folder" => self.folder = input.text().unwrap_or_default().to_string(),
         "new.browse" => return NewDeed::Browse,
         "new.cancel" => return NewDeed::Cancel,
         "new.create" => return self.create(),
         _ => {
            let part = id.strip_prefix(PART);
            let at = PARTS.iter().position(|own| Some(*own) == part);
            at.iter().for_each(|at| self.ticked[*at] = input.flag());
         }
      }

      NewDeed::Changed
   }

   fn create(&mut self) -> NewDeed {
      let given = self
         .template()
         .map(|template| template.parts.as_slice())
         .unwrap_or_default();
      let is_ticked = |part: &str| {
         let mut parts = PARTS.iter().zip(self.ticked);
         parts.any(|(own, ticked)| *own == part && ticked)
      };
      let parts = given.iter().map(|(part, _)| part.to_string());
      let parts: Vec<String> = parts.filter(|part| is_ticked(part)).collect();

      match start_battle(self.template(), &self.folder, &parts) {
         Ok(battle) => NewDeed::Open(battle),
         Err(problem) => {
            self.message = problem.message().to_string();
            NewDeed::Changed
         }
      }
   }
}

fn capitalized(word: &str) -> String {
   let mut letters = word.chars();
   let first = letters.next().map(|first| first.to_ascii_uppercase());
   first.into_iter().chain(letters).collect()
}
