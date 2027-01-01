//! The panel that shows the game's code page at a glance, and leads to the page where it is edited.

use std::rc::Rc;

use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::plain;
use crate::studio::battle::{BattleSession, Desk, Panel, column, row};
use crate::studio::form::{Element, Input};
use crate::texts::code_pages::{TextSettings, open_project};
use crate::texts::game_texts::missing;
use crate::worlds::game_file::find_project;

const NOTE: &str = "Every text of the game is encoded with its code page: one 8-bit code per character of its \
                    language. The page belongs to the project; it is edited in the project's Code page panel.";
const NO_GAME: &str = "This battle data is not inside a game (no reference/project.json in its folder or above it): \
                       its texts use the engine's default code page.";
const COMPLETE: &str = "Every character the game's saved texts use has a code.";

/// The most missing characters shown; the Code page panel lists them all.
const MISSING_SHOWN: usize = 40;

/// The page and the tab the code page is edited on.
const CODE_PAGE_PLACE: (&str, &str) = ("project", "code_page");

/// What the last check found.
#[derive(Default)]
struct Report {
   has_game: bool,
   summary: String,
   missing: String,
   is_complete: bool,
}

/// The panel.
pub struct TextPanel {
   desk: Desk,
   /// Made when the panel comes to the front: it reads every saved text of the game.
   report: Option<Report>,
}

fn describe(project: &DocumentRef) -> Outcome<Report> {
   let settings = TextSettings::of(project)?;
   let page = settings.page_path()?;
   let lacking = missing(project, &*settings.page()?)?;
   let page = page.as_ref().and_then(|page| page.file_name());
   let page = page.map_or("the engine's default page".into(), |name| name.to_string_lossy());
   let data = project.data();
   let name = data.get("name").filter(|name| name.is_true()).map(plain);
   let folder = project.folder().parent().and_then(|folder| folder.file_name());
   let name = name.unwrap_or_else(|| folder.unwrap_or_default().to_string_lossy().into_owned());
   let shown: Vec<&str> = lacking.keys().take(MISSING_SHOWN).map(String::as_str).collect();
   let more = if lacking.len() > MISSING_SHOWN { " ..." } else { "" };
   Ok(Report {
      has_game: true,
      summary: format!(
         "Game: {name}. Language: {}. Code page: {page}.",
         settings.language().unwrap_or("none named (ASCII)")
      ),
      missing: if lacking.is_empty() {
         COMPLETE.to_string()
      } else {
         format!(
            "{} character(s) the game's saved texts use have no code: {}{more}",
            lacking.len(),
            shown.join(" ")
         )
      },
      is_complete: lacking.is_empty(),
   })
}

impl TextPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::new(session),
         report: None,
      }
   }

   fn check(&self) -> Report {
      let path = self.desk.project.battle().path();
      let project = find_project(path).and_then(|_| open_project(path).ok());
      let Some(project) = project else {
         return Report {
            summary: NO_GAME.to_string(),
            is_complete: true,
            ..Report::default()
         };
      };
      describe(&project).unwrap_or_else(|problem| Report {
         has_game: true,
         summary: format!("The project's code page cannot be read: {problem}"),
         is_complete: true,
         ..Report::default()
      })
   }
}

impl Panel for TextPanel {
   fn id(&self) -> &'static str {
      "text"
   }

   fn title(&self) -> String {
      "Text".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   /// None: the code page is the project's.
   fn document(&self) -> Option<DocumentRef> {
      None
   }

   fn refresh(&mut self) {
      if self.report.is_none() {
         self.report = Some(self.check());
      }
   }

   fn hidden(&mut self) {
      self.report = None;
   }

   fn form(&self) -> Element {
      let missing = &Report::default();
      let report = self.report.as_ref().unwrap_or(missing);
      column(
         "text",
         vec![
            Element::text("note", NOTE),
            Element::text("summary", &report.summary),
            if report.is_complete {
               Element::text("missing", &report.missing)
            } else {
               Element::problem("missing", &report.missing)
            },
            row(
               "buttons",
               vec![
                  Element::button("open", "Open the code page", "").when(report.has_game),
                  Element::button("check", "Check again", ""),
               ],
            ),
         ],
      )
   }

   fn input(&mut self, id: &str, _input: Input) {
      match id {
         "check" => self.report = None,
         "open" => {
            let (page, tab) = CODE_PAGE_PLACE;
            self.desk.session.game.show_page(page, tab);
         }
         _ => {}
      }
   }
}
