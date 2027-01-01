//! The form for a new game from a template, or for a copy of one of the engine's samples.

use std::path::{Path, PathBuf};

use crate::battle::data_templates::{self, Found};
use crate::error::Outcome;
use crate::project::{new_game, samples};
use crate::refuse;
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask, AskKind, Page};

/// The template chosen first.
const FIRST_TEMPLATE: &str = "starter";

/// Width the list starts with, in pixels.
const LIST_WIDTH: i32 = 280;

const LIST: &str = "list";
const FOLDER: &str = "folder";
const NAME: &str = "name";
const BROWSE: &str = "browse";
const CREATE: &str = "create";
const CANCEL: &str = "cancel";

/// What a copy of a sample is.
const COPY_TEXT: &str = "The copy is a game of your own in the folder below: the sample's files, its own copy of the \
                         engine data it uses (data/starter) and a build-safe name. Build it with ./build gba-release \
                         --game FOLDER.";

/// What a game was made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MadeFrom {
   /// A template.
   Template,
   /// The sample with a name.
   Sample(String),
}

/// What the form asks its window to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameFormDeed {
   /// Goes away.
   Cancel,
   /// Opens the new game, by its project manifest.
   Open(PathBuf, MadeFrom),
}

/// What can be chosen.
enum Offer {
   Templates(Found),
   Samples(Vec<samples::Sample>),
}

/// The form.
pub struct GameForm {
   offer: Offer,
   chosen: usize,
   folder: String,
   name: String,
   message: String,
   deed: Option<GameFormDeed>,
   ask: Option<Ask>,
   changes: u64,
}

impl GameForm {
   fn new(offer: Offer, problems: &[String]) -> Self {
      Self {
         offer,
         chosen: 0,
         folder: String::new(),
         name: String::new(),
         message: problems.join("\n"),
         deed: None,
         ask: None,
         changes: 0,
      }
   }

   /// The form for a new game.
   pub fn new_game() -> Self {
      let found = data_templates::discover(&[]);
      let templates = found.templates.iter();
      let first = templates
         .into_iter()
         .position(|template| template.id == FIRST_TEMPLATE);
      let problems = found.problems.clone();
      let mut form = Self::new(Offer::Templates(found), &problems);
      form.chosen = first.unwrap_or_default();
      form
   }

   /// The form for a copy of a sample.
   pub fn sample() -> Self {
      let (samples, problems) = samples::discover();
      Self::new(Offer::Samples(samples), &problems)
   }

   /// What the window should do, once.
   pub fn take_deed(&mut self) -> Option<GameFormDeed> {
      self.deed.take()
   }

   fn is_sample(&self) -> bool {
      matches!(self.offer, Offer::Samples(_))
   }

   /// The choices: what the list shows, and its help.
   fn rows(&self) -> Vec<Row> {
      let row =
         |(at, (label, tip)): (usize, (String, String))| Row::new(at.to_string(), [label]).with_tip(tip);
      let shown = |folder: &Path| folder.to_string_lossy().into_owned();

      match &self.offer {
         Offer::Templates(found) => {
            let folder = |template: &data_templates::Template| template.folder.as_deref().map(shown);
            let templates = found.templates.iter();
            templates
               .map(|template| (template.label(), folder(template).unwrap_or_default()))
               .enumerate()
               .map(row)
               .collect()
         }
         Offer::Samples(samples) => samples
            .iter()
            .map(|sample| {
               let tip = format!("{}\n{}", sample.description, sample.folder.display());
               (sample.name.clone(), tip)
            })
            .enumerate()
            .map(row)
            .collect(),
      }
   }

   fn description(&self) -> Vec<Element> {
      let mut title = String::new();
      let mut lines = Vec::new();

      match &self.offer {
         Offer::Templates(found) => match found.templates.get(self.chosen) {
            Some(template) => {
               title.clone_from(&template.name);
               lines.push(format!(
                  "{}, version {}",
                  template.origin.text(),
                  template.version
               ));
               lines.push(template.description.clone());
               let parts = template.parts.iter();
               lines.extend(parts.map(|(part, files)| format!("{part}: {}", files.join(", "))));
            }
            None => lines.push("No templates found.".to_string()),
         },
         Offer::Samples(samples) => match samples.get(self.chosen) {
            Some(sample) => {
               title.clone_from(&sample.name);
               lines.push(format!("{}, version {}", sample.id, sample.version));
               lines.push(sample.description.clone());
               lines.push(COPY_TEXT.to_string());
               let shared = sample.shared_places();

               if !shared.is_empty() {
                  lines.push(format!("engine data copied along: {}", shared.join(", ")));
               }
            }
            None => lines.push("No sample projects found in the engine.".to_string()),
         },
      }

      let texts = lines.iter().enumerate().filter(|(_, line)| !line.is_empty());
      let texts = texts.map(|(at, line)| Element::text(format!("about.{at}"), line));
      std::iter::once(Element::heading("about.title", title))
         .chain(texts)
         .collect()
   }

   fn has_choice(&self) -> bool {
      self.chosen
         < match &self.offer {
            Offer::Templates(found) => found.templates.len(),
            Offer::Samples(samples) => samples.len(),
         }
   }

   /// Makes the game. Nothing is written over.
   fn create(&self) -> Outcome<GameFormDeed> {
      let folder = self.folder.trim();
      let name = Some(self.name.trim()).filter(|name| !name.is_empty());

      match &self.offer {
         Offer::Templates(found) => {
            let Some(template) = found.templates.get(self.chosen) else {
               refuse!("no template is chosen");
            };

            if folder.is_empty() {
               refuse!("name the folder");
            }

            let made = new_game::create(Path::new(folder), template, name)?;
            Ok(GameFormDeed::Open(made, MadeFrom::Template))
         }
         Offer::Samples(samples) => {
            let Some(sample) = samples.get(self.chosen) else {
               refuse!("no sample is chosen");
            };

            if folder.is_empty() {
               refuse!("name the new game's folder");
            }

            let made = samples::copy(sample, Path::new(folder), name)?;
            Ok(GameFormDeed::Open(made, MadeFrom::Sample(sample.name.clone())))
         }
      }
   }

   fn browse(&mut self) {
      let title = if self.is_sample() {
         "Folder for the copy"
      } else {
         "Folder for the new game"
      };
      self.ask = Some(Ask::path(BROWSE, AskKind::Folder, title, &[]).starting(self.folder.trim()));
   }
}

impl Page for GameForm {
   fn id(&self) -> &str {
      if self.is_sample() { "sample" } else { "new_game" }
   }

   fn title(&self) -> &str {
      if self.is_sample() {
         "Open a sample"
      } else {
         "New game"
      }
   }

   fn revision(&self) -> u64 {
      self.changes
   }

   fn form(&self) -> Element {
      let (folder_hint, browse_tip, create) = if self.is_sample() {
         (
            "the new game's folder (new or empty), e.g. in your home folder",
            "Pick the new game's folder",
            "Copy and open",
         )
      } else {
         (
            "the new game's folder (new or empty)",
            "Pick the folder",
            "Create",
         )
      };
      let list = Element::rows(LIST, self.chosen.to_string(), self.rows())
         .growing()
         .wide(LIST_WIDTH);
      let about = Element::group(Kind::Scroll, "about", self.description()).growing();
      let row = |id: &str, children| Element::group(Kind::Row, id, children);
      let mut children = vec![
         Element::heading("title", self.title()),
         Element::group(Kind::Split, "split", vec![list, about]).growing(),
         row(
            "where",
            vec![
               Element::line(FOLDER, "Folder", &self.folder)
                  .with_hint(folder_hint)
                  .growing(),
               Element::button(BROWSE, "Browse...", browse_tip),
            ],
         ),
         Element::line(NAME, "Name", &self.name).with_hint("default: the folder's name"),
      ];

      if !self.message.is_empty() {
         children.push(Element::problem("message", &self.message));
      }

      children.push(row(
         "buttons",
         vec![
            Element::button(CREATE, create, "").when(self.has_choice()),
            Element::button(CANCEL, "Cancel", ""),
         ],
      ));
      Element::group(Kind::Column, self.id(), children).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      self.changes += 1;
      let text = input.text().unwrap_or_default();

      match id {
         LIST => self.chosen = text.parse().unwrap_or(self.chosen),
         FOLDER => self.folder = text.to_string(),
         NAME => self.name = text.to_string(),
         BROWSE => self.browse(),
         CANCEL => self.deed = Some(GameFormDeed::Cancel),
         CREATE => match self.create() {
            Ok(deed) => self.deed = Some(deed),
            Err(problem) => self.message = problem.message().to_string(),
         },
         _ => {}
      }
   }

   fn take_ask(&mut self) -> Option<Ask> {
      self.ask.take()
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if let (BROWSE, Some(folder)) = (id, answer.name("path")) {
         self.folder = folder.to_string();
         self.changes += 1;
      }
   }

   fn is_dirty(&self) -> bool {
      false
   }

   fn undo_label(&self) -> Option<String> {
      None
   }

   fn redo_label(&self) -> Option<String> {
      None
   }

   fn undo(&mut self) {}

   fn redo(&mut self) {}

   fn save(&mut self) -> Outcome<()> {
      Ok(())
   }
}
