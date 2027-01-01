//! The Credits tab: the pages of the credits, pairs of a heading and names.

use std::path::Path;
use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, Panel, buttons, picture};
use super::session::AssetSession;
use super::texts::fit_state;
use crate::error::{StudioError, system_message};
use crate::python_text::{plain_line_ends, stripped};
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask, AskKind};
use crate::texts::screen_text::{ScreenFont, credits_page};
use crate::texts::text_assets::{
   CREDITS_NAMES_ROWS, CREDITS_PREFIX, CreditsPage, SCREEN_COLUMNS, check_text, credits_pages,
   format_credits, parse_credits, set_credits_pages,
};

/// Screen pixels per pixel of the preview.
const PREVIEW_ZOOM: usize = 2;

/// Width the preview starts with, in pixels.
const PREVIEW_WIDTH: i32 = 500;

const NOTE: &str =
   "Page n is the text pair numbered n; the credits sequence decides how many pages it shows.";

const IMPORT: &str = "credits.import";
const EXPORT: &str = "credits.export";

/// The Credits tab.
pub struct CreditsPanel {
   desk: Desk,
   prefix: String,
   /// The page chosen, counted from 0.
   chosen: usize,
   pages: Vec<CreditsPage>,
   problems: Vec<String>,
}

impl CreditsPanel {
   /// The tab for a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      Self {
         desk: Desk::new(session),
         prefix: CREDITS_PREFIX.to_string(),
         chosen: 0,
         pages: Vec::new(),
         problems: Vec::new(),
      }
   }

   fn page(&self) -> Option<&CreditsPage> {
      self.pages.get(self.chosen)
   }

   fn draw(&mut self) {
      let Some(page) = self.pages.get(self.chosen) else {
         self.problems = vec!["No pages. Add one or import a text file.".to_string()];
         self.desk.show("preview", None, PREVIEW_ZOOM);
         return;
      };

      match AssetSession::plain_font() {
         Ok((code_page, glyphs)) => {
            let check = |what: &str, text: &str, rows: usize| -> Vec<String> {
               let found = check_text(text, SCREEN_COLUMNS as i64, Some(rows), &code_page);
               found
                  .into_iter()
                  .map(|problem| format!("{what}: {problem}"))
                  .collect()
            };
            self.problems = check("heading", &page.heading, 1);
            self
               .problems
               .extend(check("names", &page.names, CREDITS_NAMES_ROWS));
            let font = ScreenFont {
               page: &code_page,
               glyphs: &glyphs,
            };
            let screen = credits_page(font, page);
            self.desk.show("preview", Some(screen.image), PREVIEW_ZOOM);
         }
         Err(_) => {
            self.problems = vec!["No preview: engine not found.".to_string()];
            self.desk.show("preview", None, PREVIEW_ZOOM);
         }
      }
   }

   /// Writes the pages when they changed, and shows one of them.
   fn put(&mut self, label: &str, pages: Vec<CreditsPage>, chosen: usize) {
      self.chosen = chosen;

      if pages == self.pages {
         return;
      }

      let prefix = self.prefix.clone();
      self
         .desk
         .edit(label, |data, _| set_credits_pages(data, &pages, &prefix));
   }

   fn change_page(&mut self, change: impl FnOnce(&mut CreditsPage)) {
      let mut pages = self.pages.clone();

      if let Some(page) = pages.get_mut(self.chosen) {
         change(page);
         self.put("Edit credits", pages, self.chosen);
      }
   }

   fn import(&mut self, path: &Path) {
      let text = match std::fs::read(path).map_err(|problem| system_message(&problem, path)) {
         Ok(bytes) => String::from_utf8(bytes).map_err(|_| "the file is not UTF-8 text".to_string()),
         Err(problem) => Err(problem),
      };

      match text {
         Ok(text) => {
            let pages = parse_credits(&plain_line_ends(&text));
            let count = pages.len();
            self.put("Import credits", pages, 0);
            self.desk.say(format!("{count} pages imported"));
         }
         Err(problem) => self.desk.warn("Import credits", &problem),
      }
   }

   fn export(&mut self, path: &Path) {
      let written = std::fs::write(path, format_credits(&self.pages))
         .map_err(|problem| StudioError::new(system_message(&problem, path)));

      match written {
         Ok(()) => self.desk.say(format!("Wrote {}", path.display())),
         Err(problem) => self.desk.warn("Export credits", problem.message()),
      }
   }
}

impl Panel for CreditsPanel {
   fn id(&self) -> &'static str {
      "credits"
   }

   fn title(&self) -> &'static str {
      "Credits"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.pages = credits_pages(&self.desk.session.document.data(), &self.prefix);
      self.chosen = self.chosen.min(self.pages.len().saturating_sub(1));
      self.draw();
   }

   fn form(&self) -> Element {
      let rows = self.pages.iter().enumerate().map(|(at, page)| {
         let heading = if page.heading.is_empty() {
            "(no heading)"
         } else {
            &page.heading
         };
         Row::new(at.to_string(), [format!("{:02}  {heading}", at + 1)])
      });
      let page = self.page().cloned().unwrap_or_default();
      let mut names = Element::new(Kind::Lines, "names", "Names").growing();
      names.value = page.names;
      let has_page = self.page().is_some();
      let list = vec![
         Element::line("prefix", "Key prefix", &self.prefix),
         Element::rows("pages", self.chosen.to_string(), rows.collect()).growing(),
         buttons(
            "page_buttons",
            [
               ("add", "Add page", ""),
               ("remove", "Remove", ""),
               ("up", "Up", ""),
               ("down", "Down", ""),
            ],
         ),
         buttons(
            "file_buttons",
            [
               (
                  "import",
                  "Import .txt...",
                  "Pages separated by blank lines; first line of each is the heading",
               ),
               ("export", "Export .txt...", ""),
            ],
         ),
      ];
      let middle = vec![
         Element::line("heading", "Heading", page.heading).when(has_page),
         names.when(has_page),
         fit_state(&self.problems),
         Element::note("note", NOTE),
      ];
      Element::group(
         Kind::Split,
         "credits_page",
         vec![
            Element::group(Kind::Column, "list_pane", list).wide(LIST_WIDTH),
            Element::group(Kind::Column, "fields_pane", middle).growing(),
            Element::group(Kind::Scroll, "preview_pane", vec![picture("preview")]).wide(PREVIEW_WIDTH),
         ],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = || input.text().unwrap_or_default().to_string();
      let count = self.pages.len();

      match id {
         "prefix" => {
            let prefix = stripped(&text()).to_uppercase();
            self.prefix = if prefix.is_empty() {
               CREDITS_PREFIX.to_string()
            } else {
               prefix
            };
         }
         "pages" => {
            let chosen = input.number().and_then(|page| usize::try_from(page).ok());
            self.chosen = chosen.unwrap_or(0);
         }
         "heading" => self.change_page(|page| page.heading = text()),
         "names" => self.change_page(|page| page.names = text()),
         "add" => {
            let mut pages = self.pages.clone();
            let at = if count == 0 { 0 } else { self.chosen + 1 };
            pages.insert(
               at,
               CreditsPage {
                  heading: "HEADING".to_string(),
                  names: "Name".to_string(),
               },
            );
            self.put("Add credits page", pages, at);
         }
         "remove" if self.page().is_some() => {
            let mut pages = self.pages.clone();
            pages.remove(self.chosen);
            self.put("Remove credits page", pages, self.chosen);
         }
         "up" | "down" => {
            let other = if id == "up" {
               self.chosen.checked_sub(1)
            } else {
               Some(self.chosen + 1)
            };

            if let Some(other) = other.filter(|&other| other < count) {
               let mut pages = self.pages.clone();
               pages.swap(self.chosen, other);
               self.put("Move credits page", pages, other);
            }
         }
         "import" => {
            let ask = Ask::path(IMPORT, AskKind::OpenFile, "Import credits", &["*.txt"]);
            self.desk.ask(ask);
         }
         "export" => {
            let ask =
               Ask::path(EXPORT, AskKind::SaveFile, "Export credits", &["*.txt"]).starting("credits.txt");
            self.desk.ask(ask);
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      match (id, answer.value("path").filter(|path| !path.is_empty())) {
         (IMPORT, Some(path)) => self.import(Path::new(path)),
         (EXPORT, Some(path)) => self.export(Path::new(path)),
         _ => {}
      }
   }
}
