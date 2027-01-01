//! The Text tab: the texts the manifest holds itself, drawn as the engine's text box and layers show them.

use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, Panel, asset_list, buttons, keys_of, picture, still_there};
use super::session::AssetSession;
use crate::assets::manifest;
use crate::compilers::text_encoder::{CodePage, composed};
use crate::json::Json;
use crate::studio::form::{Element, Input, Kind, Mark, MarkStyle};
use crate::studio::page::Answer;
use crate::texts::code_pages::unmapped;
use crate::texts::screen_text::{LAYER_CENTER, LAYER_CORNER, ScreenFont, text_box, text_layer};
use crate::texts::text_assets::{
   CREDITS_PREFIX, ERROR_MARK, SCREEN_COLUMNS, check_text, is_credits_key, set_text,
};

/// Characters across the engine's text box.
const TEXT_BOX_COLUMNS: usize = 27;

/// Screen pixels per pixel of the preview.
const PREVIEW_ZOOM: usize = 2;

/// Width the preview starts with, in pixels.
const PREVIEW_WIDTH: i32 = 500;

/// The ways to show a text, with the characters a line may have.
const LAYOUTS: [(&str, usize); 3] = [
   ("Text box (cutscene)", TEXT_BOX_COLUMNS),
   ("Layer, left", SCREEN_COLUMNS - 1),
   ("Layer, centred", SCREEN_COLUMNS),
];

const NEW: &str = "texts.new";
const RENAME: &str = "texts.rename";

/// The Text tab.
pub struct TextsPanel {
   desk: Desk,
   key: Option<String>,
   /// Of [`LAYOUTS`].
   layout: usize,
   /// What does not fit.
   problems: Vec<String>,
}

/// Marks the characters of a text the page lacks.
pub fn missing_marks(text: &str, page: &CodePage) -> Vec<Mark> {
   let mark = |start: usize, length: usize| Mark {
      start,
      length,
      style: MarkStyle::Problem,
      tip: "not in the game's code page".to_string(),
   };
   let mut marks = Vec::new();
   let mut at = 0;

   for line in text.split('\n') {
      if composed(line) == line {
         let mut place = at;

         for (piece, codes) in page.pieces(line) {
            let length = piece.chars().count();

            if codes.is_none() {
               marks.push(mark(place, length));
            }

            place += length;
         }
      } else {
         // The pieces' places are those of the composed text: every character of a missing one counts.
         let missing = unmapped(page, line).concat();
         let places = line
            .chars()
            .enumerate()
            .filter(|(_, character)| missing.contains(*character));
         marks.extend(places.map(|(place, _)| mark(at + place, 1)));
      }

      at += line.chars().count() + 1;
   }

   marks
}

/// What does not fit, or that all does.
pub fn fit_state(problems: &[String]) -> Element {
   let text = problems.join("\n");

   if problems.iter().any(|problem| problem.contains(ERROR_MARK)) {
      Element::problem("checks", text)
   } else if problems.is_empty() {
      Element::text("checks", "Fits.")
   } else {
      Element::text("checks", text)
   }
}

impl TextsPanel {
   /// The tab for a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      Self {
         desk: Desk::new(session),
         key: None,
         layout: 0,
         problems: Vec::new(),
      }
   }

   fn keys(&self) -> Vec<String> {
      let mut keys = keys_of(&self.desk.session, "text");
      keys.retain(|key| !is_credits_key(key, CREDITS_PREFIX));
      keys
   }

   fn text(&self) -> Option<String> {
      let data = self.desk.session.document.data();
      let asset = manifest::find(&data, self.key.as_deref()?)?;
      Some(asset.text("text").unwrap_or_default().to_string())
   }

   fn draw(&mut self) {
      let Some(text) = self.text() else {
         self.problems.clear();
         self.desk.show("preview", None, PREVIEW_ZOOM);
         return;
      };

      match self.desk.session.screen_font() {
         Ok((page, glyphs)) => {
            let font = ScreenFont {
               page: &page,
               glyphs: &glyphs,
            };
            let screen = match self.layout {
               0 => text_box(font, &text),
               1 => text_layer(font, &text, LAYER_CORNER),
               _ => text_layer(font, &text, LAYER_CENTER),
            };
            self.problems = check_text(&text, LAYOUTS[self.layout].1 as i64, None, &page);
            self.desk.show("preview", Some(screen.image), PREVIEW_ZOOM);
         }
         Err(_) => {
            self.problems = vec!["No preview: engine not found.".to_string()];
            self.desk.show("preview", None, PREVIEW_ZOOM);
         }
      }
   }
}

impl Panel for TextsPanel {
   fn id(&self) -> &'static str {
      "text"
   }

   fn title(&self) -> &'static str {
      "Text"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.key = still_there(self.key.as_deref(), &self.keys());
      self.draw();
   }

   fn form(&self) -> Element {
      let session = &self.desk.session;
      let text = self.text();
      let mut edit = Element::new(Kind::Code, "text", "")
         .when(text.is_some())
         .growing();
      edit.value = text.unwrap_or_default();

      if let Ok((page, _)) = session.screen_font() {
         edit.marks = missing_marks(&edit.value, &page);
      }

      let layouts = LAYOUTS
         .iter()
         .enumerate()
         .map(|(at, (label, _))| (at.to_string(), *label));
      let list = Element::group(
         Kind::Column,
         "list_pane",
         vec![
            Element::heading("texts_heading", "Texts"),
            asset_list("texts", self.key.as_deref(), &self.keys(), session),
            buttons(
               "text_buttons",
               [
                  ("new", "New...", ""),
                  ("rename", "Rename...", ""),
                  ("delete", "Delete", ""),
               ],
            ),
         ],
      );
      let middle = vec![edit, fit_state(&self.problems)];
      let right = vec![
         Element::choice("layout", "Shown as", self.layout.to_string(), layouts),
         picture("preview"),
      ];
      Element::group(
         Kind::Split,
         "text_page",
         vec![
            list.wide(LIST_WIDTH),
            Element::group(Kind::Column, "text_pane", middle).growing(),
            Element::group(Kind::Scroll, "preview_pane", right).wide(PREVIEW_WIDTH),
         ],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      let key = self.key.clone();

      match (id, key) {
         ("texts", _) => self.key = input.text().map(str::to_string),
         ("layout", _) => {
            let layout = input.number().and_then(|layout| usize::try_from(layout).ok());
            self.layout = layout.unwrap_or(0).min(LAYOUTS.len() - 1);
         }
         ("text", Some(key)) => {
            let text = input.text().unwrap_or_default();

            if self.text().as_deref() != Some(text) {
               self.desk.edit("Edit text", |data, _| set_text(data, &key, text));
            }
         }
         ("new", _) => self.desk.ask_key(NEW, "New text", "text:NEW TEXT"),
         ("rename", Some(key)) => self.desk.ask_key(RENAME, "Rename text", &key),
         ("delete", Some(key)) => {
            let deleted = self
               .desk
               .edit("Delete text", |data, _| manifest::remove(data, &key));

            if deleted.is_some() {
               self.key = None;
            }
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let Some(new) = answer.name("key") else {
         return;
      };

      match (id, self.key.clone()) {
         (NEW, _) => {
            let asset = Json::object([("key", new.into()), ("kind", "text".into()), ("text", "".into())]);
            let added = self
               .desk
               .edit("New text", |data, _| manifest::add(data, asset, None));

            if added.is_some() {
               self.key = Some(new.to_string());
            }
         }
         (RENAME, Some(old)) if old != new && self.desk.rename("Rename text", &old, new) => {
            self.key = Some(new.to_string());
         }
         _ => {}
      }
   }
}
