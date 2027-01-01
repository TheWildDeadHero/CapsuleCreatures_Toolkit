//! The page of a game's code page: which character each text code is, what the game's texts lack, and aliases.

use std::rc::Rc;

use indexmap::IndexMap;

use super::desk::{buttons, picture};
use super::picture_view::{Hit, Over, PictureView};
use crate::compilers::PixelImage;
use crate::compilers::colors::Rgb;
use crate::compilers::text_encoder::{CODE_PAGE_SCHEMA, CodePage, MAX_GLYPH_CODE, composed, default_page};
use crate::documents::{DocumentRef, Owner};
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::studio::GameRef;
use crate::studio::canvas::{Canvas, Draw, Paint, Pointer, Rect};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask, Page};
use crate::texts::code_pages::{
   self, Glyphs, ROW_CODES, TextSettings, character_name, code_key, code_points,
};
use crate::texts::game_texts;

/// A code's cell in the grid, the space for the names of rows and columns, and the glyph in it, in pixels.
const CELL_WIDTH: usize = 40;
const CELL_HEIGHT: usize = 24;
const MARGIN: usize = 24;
const GLYPH_ZOOM: usize = 2;

const FREE: Rgb = [244; 3];
const CONTROL: Rgb = [208, 208, 216];
const USED: Rgb = [255; 3];
const LINES: Rgb = [200; 3];
const INK: Paint = Paint(0xFF20_2028);
const CHOSEN: Paint = Paint(0xFFFF_3030);

/// The colors of a glyph's pixel values, but for 0.
const GLYPH_INK: Rgb = [24, 24, 32];
const GLYPH_SHADE: Rgb = [150, 150, 165];
const SHADE_VALUE: u8 = 2;

/// Places of a missing character that are named.
const PLACES_SHOWN: usize = 3;

/// Most characters typed for a code.
const MAX_TYPED: usize = 8;

/// Width the lists start with, in pixels.
const LISTS_WIDTH: i32 = 420;

const GRID: &str = "grid";
const NEW_ALIAS: &str = "alias.new";
const MISSING_ALIAS: &str = "alias.missing";

/// What is known about the code page as it is now.
struct Facts {
   page: Rc<CodePage>,
   glyphs: Glyphs,
   font_problem: Option<String>,
   missing: Result<IndexMap<String, Vec<String>>, String>,
   /// Why the page cannot be edited or read.
   problem: Option<String>,
}

/// The page of a game's code page.
pub struct CodePagePage {
   game: GameRef,
   owner: Rc<Owner>,
   document: Option<DocumentRef>,
   facts: Option<Facts>,
   /// The page's and the game's revision the facts are of.
   counted: Option<(u64, u64)>,
   code: u8,
   /// The code that was brought into view.
   seen: Option<u8>,
   hovered: Option<u8>,
   missing: Option<String>,
   alias: Option<String>,
   view: PictureView,
   changes: u64,
   status: Option<String>,
   ask: Option<Ask>,
}

/// A character with its code points and its Unicode name.
fn character_line(text: &str) -> String {
   let name = text.chars().next().map(character_name).unwrap_or_default();
   format!("{text}  {} {name}", code_points(text))
      .trim_end()
      .to_string()
}

fn cell_place(code: u8) -> (usize, usize) {
   let code = usize::from(code);
   (
      MARGIN + code % ROW_CODES * CELL_WIDTH,
      MARGIN + code / ROW_CODES * CELL_HEIGHT,
   )
}

fn code_at(x: i64, y: i64) -> Option<u8> {
   let place = |at: i64, size: usize| Some(usize::try_from(at).ok()?.checked_sub(MARGIN)? / size);
   let (column, row) = (place(x, CELL_WIDTH)?, place(y, CELL_HEIGHT)?);
   let code = (column < ROW_CODES).then_some(row * ROW_CODES + column)?;
   u8::try_from(code).ok()
}

/// Draws the grid: a cell per code with its glyph; the characters are written over it.
fn draw_grid(page: &CodePage, glyphs: &Glyphs) -> PixelImage {
   let (w, h) = (
      MARGIN + ROW_CODES * CELL_WIDTH + 1,
      MARGIN + ROW_CODES * CELL_HEIGHT + 1,
   );
   let mut image = PixelImage::new(w, h);
   image.fill(LINES);

   for code in 0..=u8::MAX {
      let (left, top) = cell_place(code);
      let is_used = page.characters.contains_key(&code);
      let back = match code {
         _ if code > MAX_GLYPH_CODE => CONTROL,
         _ if is_used => USED,
         _ => FREE,
      };

      for y in 1..CELL_HEIGHT {
         for x in 1..CELL_WIDTH {
            image.set(left + x, top + y, back);
         }
      }

      let Some(cell) = glyphs.get(&code).filter(|_| is_used) else {
         continue;
      };

      for (y, row) in cell.iter().enumerate() {
         for (x, &value) in row.iter().enumerate().filter(|(_, value)| **value != 0) {
            let color = if value == SHADE_VALUE {
               GLYPH_SHADE
            } else {
               GLYPH_INK
            };

            for at in 0..GLYPH_ZOOM * GLYPH_ZOOM {
               let (dx, dy) = (at % GLYPH_ZOOM, at / GLYPH_ZOOM);
               image.set(
                  left + 3 + x * GLYPH_ZOOM + dx,
                  top + 4 + y * GLYPH_ZOOM + dy,
                  color,
               );
            }
         }
      }
   }

   image
}

impl CodePagePage {
   /// The page for a game.
   pub fn new(game: &GameRef) -> Self {
      let mut page = Self {
         game: Rc::clone(game),
         owner: Rc::default(),
         document: None,
         facts: None,
         counted: None,
         code: 0,
         seen: None,
         hovered: None,
         missing: None,
         alias: None,
         view: PictureView::default(),
         changes: 0,
         status: None,
         ask: None,
      };
      page.refresh();
      page
   }

   /// Opens the game's code page, if it has one; tells why there is none.
   fn open(&mut self) -> Option<String> {
      let Some(project) = self.game.project() else {
         return Some("No project open.".to_string());
      };

      if self.document.is_some() {
         return None;
      }

      let path = TextSettings::of(project).and_then(|settings| settings.page_path());
      let opened = path.and_then(|path| match path {
         Some(path) => self
            .game
            .workspace()
            .open_with(&path, CODE_PAGE_SCHEMA, &self.owner, |_| {
               code_pages::open_page(project)
            }),
         None => code_pages::open_page(project),
      });

      match opened {
         Ok(document) => {
            self.document = Some(document);
            None
         }
         Err(problem) => Some(problem.message().to_string()),
      }
   }

   fn refresh(&mut self) {
      let why = self.open();
      let revision = |document: Option<&DocumentRef>| document.map_or(0, |document| document.revision() + 1);
      let counted = (revision(self.document.as_ref()), revision(self.game.project()));

      if self.counted != Some(counted) {
         self.counted = Some(counted);
         self.facts = self.read_facts(why);
      }

      let Some(facts) = &self.facts else {
         return;
      };
      let has = |key: &String| {
         facts
            .missing
            .as_ref()
            .is_ok_and(|missing| missing.contains_key(key))
      };
      self.missing = self.missing.take().filter(has);
      self.view.show(Some(draw_grid(&facts.page, &facts.glyphs)), 1);
      self.view.show_over(self.over_grid(&facts.page));
   }

   fn read_facts(&self, why: Option<String>) -> Option<Facts> {
      let own = self.document.as_ref().map(|document| {
         let origin = document.path().to_string_lossy();
         CodePage::new(&document.data(), &origin).map(Rc::new)
      });
      let (page, problem) = match own {
         Some(Ok(page)) => (page, why),
         Some(Err(problem)) => (default_page().ok()?, Some(problem.message().to_string())),
         None => (default_page().ok()?, why),
      };
      let settings = self.game.project().map(|project| TextSettings::of(project));
      let settings = settings.and_then(Result::ok);
      let glyphs = settings
         .as_ref()
         .and_then(|settings| settings.glyphs(&page).ok())
         .unwrap_or_default();
      let missing = match self.game.project() {
         Some(project) => {
            game_texts::missing(project, &page).map_err(|problem| problem.message().to_string())
         }
         None => Ok(IndexMap::new()),
      };
      Some(Facts {
         font_problem: settings.and_then(|settings| settings.font_problem(&page)),
         page,
         glyphs,
         missing,
         problem,
      })
   }

   fn over_grid(&self, page: &CodePage) -> Vec<Over> {
      let label = |x: usize, y: usize, text: String| Over::Text(x as i64, y as i64, text, INK);
      let mut over = Vec::new();

      for at in 0..ROW_CODES {
         let (x, _) = cell_place(at as u8);
         let (_, y) = cell_place((at * ROW_CODES) as u8);
         over.push(label(x + CELL_WIDTH / 2, 4, format!("{at:X}")));
         over.push(label(2, y + 4, format!("{:02X}", at * ROW_CODES)));
      }

      for code in 0..=u8::MAX {
         let (x, y) = cell_place(code);

         if code > MAX_GLYPH_CODE {
            over.push(label(x + 8, y + 4, "ctl".to_string()));
         } else if let Some(text) = page.characters.get(&code) {
            over.push(label(x + CELL_WIDTH / 2 + 3, y + 4, text.clone()));
         }
      }

      let (x, y) = cell_place(self.code);
      let area = (x as i64, y as i64, CELL_WIDTH as i64, CELL_HEIGHT as i64);
      over.push(Over::Frame(area, CHOSEN));
      over
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn edit(&mut self, label: &str, change: impl FnOnce(&mut Json) -> Outcome<()>) {
      let Some(document) = &self.document else {
         return;
      };

      if let Err(problem) = document.edit(label, change) {
         let problem = problem.message();
         self.status = Some(format!("{label}: {problem}"));
         self.ask = Some(Ask::tell(label, problem));
      }
   }

   fn character(&self) -> Option<&String> {
      self.facts.as_ref()?.page.characters.get(&self.code)
   }

   fn set_character(&mut self, text: &str) {
      let code = self.code;
      let text: String = text.chars().take(MAX_TYPED).collect();

      if text.is_empty() {
         self.unset_character();
      } else if self.character() != Some(&composed(&text)) {
         self.edit(&format!("Set {}", code_key(code)), |data| {
            code_pages::set_code(data, code, &text)
         });
      }
   }

   fn unset_character(&mut self) {
      let code = self.code;

      if self.character().is_some() {
         self.edit(&format!("Unset {}", code_key(code)), |data| {
            code_pages::unset_code(data, code)
         });
      }
   }

   fn make_own(&mut self) {
      let Some(project) = self.game.project().cloned() else {
         return;
      };
      let label = "Own code page";
      let made = project.edit(label, |data| {
         code_pages::import_page(data, project.path(), None, None, false)
      });

      if let Err(problem) = made {
         let problem = problem.message();
         self.status = Some(format!("{label}: {problem}"));
         self.ask = Some(Ask::tell(label, problem));
      }
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   /// What a code is, for people.
   fn code_text(&self, code: u8) -> String {
      let key = code_key(code);
      let Some(facts) = &self.facts else {
         return key;
      };

      match facts.page.characters.get(&code) {
         _ if code > MAX_GLYPH_CODE => format!("{key}: a text control code"),
         None => format!("{key}: no character"),
         Some(text) => {
            let lacks = !facts.glyphs.contains_key(&code);
            let note = if lacks {
               " (the font has no glyph for it)"
            } else {
               ""
            };
            format!("{key}: {}{note}", character_line(text))
         }
      }
   }

   fn header(&self) -> Element {
      let problem = self.facts.as_ref().and_then(|facts| facts.problem.as_ref());
      let text = match (&self.document, &self.facts) {
         (Some(document), Some(facts)) => {
            let name = document.path().file_name().unwrap_or_default().to_string_lossy();
            let mark = if document.is_dirty() { " *" } else { "" };
            format!("Language {}: {name}{mark}", repr_text(&facts.page.id))
         }
         _ => format!(
            "{}\nShown: the engine's default page (printable ASCII).",
            problem.cloned().unwrap_or_default()
         ),
      };
      let mut elements = vec![Element::text("header", text).growing()];

      if self.game.project().is_some() && self.document.is_none() {
         let tip = "Copies the engine's default page into data/text/ and names it in the project";
         elements.push(Element::button("own", "Give the game its own code page", tip));
      }

      Element::group(Kind::Row, "header_row", elements)
   }

   fn hover_text(&self) -> Element {
      Element::text("hovered", self.code_text(self.hovered.unwrap_or(self.code)))
   }

   fn grid_pane(&self) -> Element {
      let is_control = self.code > MAX_GLYPH_CODE;
      let is_open = self.document.is_some() && !is_control;
      let control = if is_control { " (control)" } else { "" };
      let character = self.character().cloned().unwrap_or_default();
      let mut elements = vec![
         self.header(),
         Element::group(Kind::Scroll, "grid_pane", vec![picture(GRID)]).growing(),
         self.hover_text(),
         Element::group(
            Kind::Row,
            "code_row",
            vec![
               Element::line(
                  "character",
                  format!("Code {}{control}", code_key(self.code)),
                  character,
               )
               .with_tip("Give the code this character")
               .when(is_open),
               Element::button("unset", "Unset", "Leave the code without a character").when(is_open),
            ],
         ),
      ];
      let facts = self.facts.as_ref();
      let page_problem = facts
         .filter(|_| self.document.is_some())
         .and_then(|facts| facts.problem.as_ref());
      elements.extend(page_problem.map(|problem| Element::problem("page_problem", problem)));
      let font_problem = facts.and_then(|facts| facts.font_problem.as_ref());
      elements.extend(font_problem.map(|problem| Element::problem("font_problem", problem)));
      Element::group(Kind::Column, "codes", elements)
   }

   fn missing_list(&self) -> Element {
      let missing = self.facts.as_ref().map(|facts| &facts.missing);
      let rows = match missing {
         None => Vec::new(),
         Some(Err(problem)) => vec![Row::new("", [format!("({problem})")])],
         Some(Ok(missing)) if missing.is_empty() => {
            let text = "(none: the page has every character the texts use)";
            vec![Row::new("", [text])]
         }
         Some(Ok(missing)) => {
            let rows = missing.iter().map(|(character, places)| {
               let shown = &places[..places.len().min(PLACES_SHOWN)];
               let more = match places.len() - shown.len() {
                  0 => String::new(),
                  more => format!(" and {more} more"),
               };
               let text = format!("{}  ({}{more})", character_line(character), shown.join("; "));
               Row::new(character, [text]).with_tip(places.join("\n"))
            });
            rows.collect()
         }
      };
      Element::rows("missing", self.missing.as_deref().unwrap_or_default(), rows).growing()
   }

   fn lists_pane(&self) -> Element {
      let is_open = self.document.is_some();
      let data = self.document.as_ref().map(|document| document.data());
      let aliases = data
         .as_ref()
         .and_then(|data| data.get("aliases"))
         .and_then(Json::as_object);
      let aliases = aliases.into_iter().flatten();
      let rows = aliases.map(|(text, target)| Row::new(text, [text.clone(), plain(target)]));
      let columns = [("Text", CellForm::Text), ("Encodes as", CellForm::Text)];
      let chosen = self.alias.as_deref().unwrap_or_default();
      let mut missing_buttons = buttons(
         "missing_buttons",
         [
            (
               "give",
               "Give it the selected code",
               "The selected grid code gets the character picked in this list",
            ),
            (
               "fold",
               "Alias...",
               "Fold the character onto text the page maps (e.g. a curly quote onto ')",
            ),
         ],
      );
      let mut alias_buttons = buttons(
         "alias_buttons",
         [("add_alias", "Add...", ""), ("remove_alias", "Remove", "")],
      );

      for button in missing_buttons
         .children
         .iter_mut()
         .chain(&mut alias_buttons.children)
      {
         button.enabled = is_open;
      }

      Element::group(
         Kind::Column,
         "lists",
         vec![
            Element::heading(
               "missing_heading",
               "Characters the game's texts use that the page lacks",
            ),
            self.missing_list(),
            missing_buttons,
            Element::heading("aliases_heading", "Aliases"),
            Element::table("aliases", chosen, columns, rows.collect()).growing(),
            alias_buttons,
         ],
      )
   }
}

/// The question what a text encodes as.
fn target_line(text: &str) -> Element {
   let label = format!("{} encodes as (mapped characters):", repr_text(text));
   Element::line("target", label, "")
}

impl Canvas for CodePagePage {
   fn size(&mut self, _view_width: f64) -> (f64, f64) {
      self.view.size()
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      self.view.sheet(use_sheet);
   }

   fn draw(&self, _region: Rect) -> Vec<Draw> {
      self.view.draw()
   }

   fn pointer(&mut self, event: Pointer) {
      match self.view.pointer(event) {
         Some(Hit::Press(_, x, y)) => {
            if let Some(code) = code_at(x, y) {
               self.code = code;
               self.changes += 1;
               self.refresh();
            }
         }
         Some(Hit::Hover(x, y)) => self.hovered = code_at(x, y),
         Some(Hit::Leave) => self.hovered = None,
         _ => {}
      }
   }

   fn key(&mut self, key: &str) -> bool {
      let row = ROW_CODES as u8;
      let code = match key {
         "Left" => self.code.checked_sub(1),
         "Right" => self.code.checked_add(1),
         "Up" => self.code.checked_sub(row),
         "Down" => self.code.checked_add(row),
         _ => return false,
      };

      if let Some(code) = code {
         self.code = code;
         self.changes += 1;
         self.refresh();
      }

      true
   }

   fn take_wanted(&mut self) -> Option<Rect> {
      if self.seen == Some(self.code) {
         return None;
      }

      self.seen = Some(self.code);
      let (x, y) = cell_place(self.code);
      Some(Rect::new(
         x as f64,
         y as f64,
         CELL_WIDTH as f64,
         CELL_HEIGHT as f64,
      ))
   }

   fn take_damage(&mut self) -> Option<Rect> {
      self.view.take_damage()
   }
}

impl Page for CodePagePage {
   fn id(&self) -> &str {
      "codepage"
   }

   fn title(&self) -> &str {
      "Code page"
   }

   fn revision(&self) -> u64 {
      let project = self.game.project().map_or(0, |project| project.revision());
      let own = self.document.as_ref().map_or(0, |document| document.revision());
      self.changes + project + own
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "code_page",
         vec![self.grid_pane().growing(), self.lists_pane().wide(LISTS_WIDTH)],
      )
   }

   fn hover_elements(&self) -> Vec<Element> {
      vec![self.hover_text()]
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = input.text().unwrap_or_default().to_string();
      self.changes += 1;

      match id {
         "own" => self.make_own(),
         "character" => self.set_character(&text),
         "unset" => self.unset_character(),
         "missing" => self.missing = Some(text),
         "give" => {
            let code = self.code;

            if let Some(character) = self.missing.clone() {
               self.edit(&format!("Set {}", code_key(code)), |data| {
                  code_pages::set_code(data, code, &character)
               });
            }
         }
         "fold" => {
            if let Some(character) = &self.missing {
               let line = target_line(character);
               self.ask = Some(Ask::form(MISSING_ALIAS, "Alias", "OK", vec![line]));
            }
         }
         "aliases" => self.alias = Some(text),
         "add_alias" => {
            let elements = vec![
               Element::line("text", "Text to fold (e.g. a curly quote):", ""),
               Element::line("target", "Encodes as (mapped characters):", ""),
            ];
            self.ask = Some(Ask::form(NEW_ALIAS, "Alias", "OK", elements));
         }
         "remove_alias" => {
            if let Some(alias) = self.alias.take() {
               self.edit("Remove alias", |data| code_pages::set_alias(data, &alias, None));
            }
         }
         _ => {}
      }

      self.refresh();
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      (id == GRID).then_some(self as &mut dyn Canvas)
   }

   fn take_ask(&mut self) -> Option<Ask> {
      self.ask.take()
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let given = |id: &str| answer.value(id).filter(|text| !text.is_empty());
      let text = match id {
         MISSING_ALIAS => self.missing.clone(),
         _ => given("text").map(str::to_string),
      };

      if let Some((text, target)) = text.zip(given("target")) {
         self.edit("Alias", |data| code_pages::set_alias(data, &text, Some(target)));
      }

      self.changes += 1;
      self.refresh();
   }

   fn take_status(&mut self) -> Option<String> {
      self.status.take()
   }

   fn shown(&mut self) {
      // The game's texts and fonts may have changed on other pages.
      self.counted = None;
      self.changes += 1;
      self.refresh();
   }

   fn is_dirty(&self) -> bool {
      self.document.as_ref().is_some_and(|document| document.is_dirty())
         || self.game.project().is_some_and(|project| project.is_dirty())
   }

   fn undo_label(&self) -> Option<String> {
      self.document.as_ref()?.undo_label()
   }

   fn redo_label(&self) -> Option<String> {
      self.document.as_ref()?.redo_label()
   }

   fn undo(&mut self) {
      if let Some(document) = &self.document {
         document.undo();
      }

      self.refresh();
   }

   fn redo(&mut self) {
      if let Some(document) = &self.document {
         document.redo();
      }

      self.refresh();
   }

   fn save(&mut self) -> Outcome<()> {
      let documents = self.game.project().into_iter().chain(&self.document);
      documents
         .filter(|document| document.is_dirty())
         .try_for_each(|document| document.save())
   }
}
