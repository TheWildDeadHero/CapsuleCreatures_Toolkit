//! The Text tables tab: the texts of a table with their fit to its box, a preview, and the languages beside each other.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, Panel, buttons, choice_of, picture, state};
use super::markup::{self, MarkupNames};
use super::session::AssetSession;
use super::text_languages::{Languages, languages_of};
use crate::assets::asset_tables::{self, TableRef};
use crate::compilers::assets::includes::Wrap;
use crate::compilers::font_compiler::CompiledFont;
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::Json;
use crate::studio::form::{CellForm, Element, Input, Kind, MenuItem, Row, Tone};
use crate::studio::page::Answer;
use crate::texts::box_preview::{self, BoxFonts};
use crate::texts::boxes;
use crate::texts::drawing::{Canvas, Line, Pens, draw_lines, screens};
use crate::texts::tables::{self, TableFit, TextFit, TextRow};
use crate::texts::window::KeyPolicy;

/// Stands in front of the keys of texts with problems.
const PROBLEM_MARK: char = '!';

/// Screen pixels per pixel of the preview.
const PREVIEW_ZOOM: usize = 2;

/// Width the preview starts with, in pixels.
const PREVIEW_WIDTH: i32 = 500;

/// Most pixels and lines of a box.
const BOX_MAX: i64 = 4095;

/// What the choice of a text's font says for the box's.
const BOX_FONT: &str = "(the box's font)";

/// Pixels around the lines of a bare box.
const BARE_MARGIN: i64 = 4;

/// What the choice of a style says for none.
const BARE_BOX: &str = "(the bare box)";

/// What the choice of a table's language says for none.
const EVERY_LANGUAGE_TEXT: &str = "(every language)";

const NO_TABLE: &str = "Save the manifest and list text tables in it (Manifest panel) to edit them here.";

/// The column of the lines that has a tip.
const WIDTH_COLUMN: usize = 1;

const NEW: &str = "table.new";
const RENAME: &str = "table.rename";

/// What is only read again when a file changed: the table's fit and its languages.
struct Counted {
   /// The table and what its parts were changed to.
   of: (PathBuf, u64, bool),
   fit: TableFit,
   languages: Languages,
}

/// The Text tables tab.
pub struct TextTablesPanel {
   desk: Desk,
   refs: Vec<TableRef>,
   path: Option<PathBuf>,
   table: Option<DocumentRef>,
   key: Option<String>,
   filter: String,
   names: MarkupNames,
   /// Characters into the text the cursor is at.
   cursor: usize,
   fit: Option<TextFit>,
   counted: Option<Counted>,
   /// The style the preview uses; nothing: the bare box.
   style: Option<String>,
   /// Whether the style was chosen; else the first one is.
   has_chosen_style: bool,
   /// The wait shown, and how many there are.
   screen: i64,
   screens: usize,
   missing_only: bool,
}

impl TextTablesPanel {
   /// The tab for a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      Self {
         desk: Desk::new(session),
         refs: Vec::new(),
         path: None,
         table: None,
         key: None,
         filter: String::new(),
         names: MarkupNames::default(),
         cursor: 0,
         fit: None,
         counted: None,
         style: None,
         has_chosen_style: false,
         screen: 0,
         screens: 1,
         missing_only: false,
      }
   }

   /// The chosen text.
   fn row(&self) -> Option<TextRow> {
      let table = self.table.as_ref()?;
      let row = tables::entry(&table.data(), self.key.as_deref()?);
      row.ok()
   }

   /// The keys the filter lets through.
   fn shown_keys(&self) -> Vec<String> {
      let Some(table) = &self.table else {
         return Vec::new();
      };
      let needle = self.filter.trim().to_lowercase();
      let mut rows = tables::rows(&table.data());
      rows.retain(|row| {
         needle.is_empty()
            || row.key.to_lowercase().contains(&needle)
            || row.text.to_lowercase().contains(&needle)
      });
      rows.into_iter().map(|row| row.key).collect()
   }

   fn edit(&mut self, label: &str, change: impl FnOnce(&mut Json, &std::path::Path) -> Outcome<()>) -> bool {
      let Some(table) = self.table.clone() else {
         return false;
      };
      let file = table.path().to_path_buf();
      self
         .desk
         .edit_in(label, &table, |data| change(data, &file))
         .is_some()
   }

   fn edit_text(&mut self, text: &str) {
      if let Some(row) = self.row().filter(|row| row.text != text) {
         self.edit("Edit text", |data, file| {
            tables::set_text(data, file, &row.key, text)
         });
      }
   }

   /// The keys the other tables of the same build have.
   fn other_keys(&self) -> Vec<String> {
      let mine = self.language();
      let session = &self.desk.session;
      let others = self.refs.iter().filter(|other| {
         let is_same_build =
            other.is_listed && (mine.is_empty() || other.language.is_empty() || other.language == mine);
         Some(&other.path) != self.path.as_ref() && is_same_build
      });
      others
         .filter_map(|other| session.table(&other.path).ok())
         .flat_map(|table| {
            tables::rows(&table.data())
               .into_iter()
               .map(|row| row.key)
               .collect::<Vec<_>>()
         })
         .collect()
   }

   fn language(&self) -> String {
      let data = self.table.as_ref().map(|table| table.data());
      let language = data.as_ref().and_then(|data| data.text("language"));
      language.unwrap_or_default().to_string()
   }

   /// The text in the other languages.
   fn others(&self) -> String {
      let (Some(key), language) = (&self.key, self.language()) else {
         return String::new();
      };
      let lines = self.refs.iter().filter_map(|other| {
         if Some(&other.path) == self.path.as_ref() || other.language == language {
            return None;
         }

         let table = self.desk.session.table(&other.path).ok()?;
         let row = tables::entry(&table.data(), key).ok()?;
         Some(format!("[{}] {}", other.language, row.text))
      });
      lines.collect::<Vec<_>>().join("\n")
   }

   // -- what is read again after a change ----------------------------------------------------------------------------

   fn count(&mut self) {
      let session = Rc::clone(&self.desk.session);
      let (Some(path), Some(table)) = (&self.path, &self.table) else {
         self.counted = None;
         return;
      };
      let of = (path.clone(), session.data_revision(), self.missing_only);

      if self.counted.as_ref().is_some_and(|counted| counted.of == of) {
         return;
      }

      let fit = tables::check_table(&session.context(), &table.data(), table.path());
      let languages = languages_of(&session, &self.refs, table, self.missing_only);
      // Reading the other languages opens their tables, which counts as a change of the session.
      let of = (path.clone(), session.data_revision(), self.missing_only);
      self.counted = Some(Counted { of, fit, languages });
   }

   fn draw(&mut self) {
      let shown = self.preview();

      match shown {
         Ok(canvas) => self
            .desk
            .show("preview", canvas.map(|canvas| canvas.image), PREVIEW_ZOOM),
         Err(problem) => self.desk.say(problem.message()),
      }
   }

   /// The text in the box; nothing when it does not compile.
   fn preview(&mut self) -> Outcome<Option<Canvas>> {
      let session = Rc::clone(&self.desk.session);
      let (Some(table), Some(fit)) = (&self.table, &self.fit) else {
         return Ok(None);
      };
      let Some(font) = fit.font.as_ref().filter(|_| fit.error.is_none()) else {
         return Ok(None);
      };
      let context = session.context();
      let font = context.font(font)?;
      let placeholders = context.placeholder_codes()?;
      let data = session.document.data();
      let style = self.style.as_ref().and_then(|key| boxes::find(&data, key).ok());
      let most = |count: usize| (count as i64 - 1).max(0);

      if let Some(style) = style {
         let folder = session.document.folder();
         let fonts = BoxFonts {
            font,
            controls: BTreeMap::new(),
         };
         let run = box_preview::typing(
            style,
            &fonts,
            &fit.codes,
            KeyPolicy::default(),
            &placeholders,
            folder,
         );
         self.screens = run.stops().len();
         self.screen = self.screen.clamp(0, most(self.screens));
         let frame = box_preview::stop_frame(&run, self.screen);
         return box_preview::picture(style, Some((&run, frame)), folder).map(Some);
      }

      let lines = tables::box_of(&table.data())
         .integer("lines")
         .filter(|&lines| lines > 0)
         .unwrap_or(1);
      let shown = screens(&fit.codes, lines as usize, &placeholders);
      self.screens = shown.len();
      self.screen = self.screen.clamp(0, most(self.screens));
      let screen = shown.get(self.screen as usize).cloned().unwrap_or_default();
      Ok(Some(bare_box(&font, &screen, lines, fit.box_width)))
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn list_pane(&self) -> Element {
      let bad: HashSet<&str> = self
         .counted
         .iter()
         .flat_map(|counted| &counted.fit.problems)
         .map(|problem| problem.key.as_str())
         .collect();
      let rows = self.shown_keys().into_iter().map(|key| {
         if bad.contains(key.as_str()) {
            let text = format!("{PROBLEM_MARK} {key}");
            Row::new(key, [text]).toned(Tone::Problem)
         } else {
            Row::new(&key, [&key])
         }
      });
      let path_key = |path: &PathBuf| path.to_string_lossy().into_owned();
      let tables = self.refs.iter().map(|table| {
         (
            path_key(&table.path),
            format!("{} [{}]", table.label, table.language),
         )
      });
      let chosen = self.path.as_ref().map(path_key).unwrap_or_default();
      Element::group(
         Kind::Column,
         "list_pane",
         vec![
            Element::choice("table", "Table", chosen, tables),
            Element::new(Kind::Search, "filter", "Filter keys and texts").with_value(&self.filter),
            Element::rows("texts", self.key.as_deref().unwrap_or_default(), rows.collect()).growing(),
            buttons(
               "text_buttons",
               [
                  ("new", "Add...", ""),
                  ("rename", "Rename...", ""),
                  ("remove", "Remove", ""),
               ],
            ),
         ],
      )
   }

   fn text_elements(&self) -> Vec<Element> {
      let row = self.row();
      let is_there = row.is_some();
      let row = row.unwrap_or(TextRow {
         key: String::new(),
         text: String::new(),
         wrap: Wrap::Original.name().to_string(),
         font: None,
      });
      let fonts = self.fonts();
      let mut edit = Element::new(Kind::Code, "text", "").when(is_there).growing();
      edit.marks = self.names.marks(&row.text);
      edit.value = row.text;
      let wrap_tip = "original: the authored breaks stay and each line must fit the box; auto: broken to the box at \
                      spaces, a new page after the box's lines";
      let font = row.font.as_deref().unwrap_or(BOX_FONT);
      let fonts = std::iter::once(BOX_FONT.to_string()).chain(fonts);
      let bar = vec![
         choice_of("wrap", "Wrap", &row.wrap, Wrap::ALL.map(Wrap::name))
            .with_tip(wrap_tip)
            .when(is_there),
         choice_of("font", "Font", font, fonts).when(is_there),
         markup::insert_choice(&self.desk.session.context()).when(is_there),
      ];
      let (problem, verdict) = self.verdict();
      vec![
         Element::group(Kind::Row, "text_bar", bar),
         edit,
         state("verdict", problem.as_deref(), &verdict),
         self.lines(),
         Element::text("others", self.others()),
      ]
   }

   fn fonts(&self) -> Vec<String> {
      let data = self.table.as_ref().map(|table| table.data());
      let fonts = data
         .as_ref()
         .and_then(|data| data.get("fonts"))
         .and_then(Json::as_object);
      fonts
         .into_iter()
         .flatten()
         .map(|(name, _)| name.clone())
         .collect()
   }

   /// What is wrong with the text's fit, or that it fits.
   fn verdict(&self) -> (Option<String>, String) {
      let Some(fit) = &self.fit else {
         return (None, String::new());
      };

      if let Some(problem) = &fit.error {
         return (Some(format!("Does not compile: {problem}")), String::new());
      }

      // The first of the widest lines, as in the list.
      let worst = fit.over().fold(None, |worst: Option<&tables::LineFit>, line| {
         worst.filter(|worst| worst.width >= line.width).or(Some(line))
      });

      if let Some(worst) = worst {
         let text = format!(
            "{} line(s) wider than the box ({} px): line {} is {} px",
            fit.over().count(),
            fit.box_width,
            worst.number,
            worst.width
         );
         return (Some(text), String::new());
      }

      let text = match (fit.lines.is_empty(), fit.box_width) {
         (false, _) => "Fits the box.",
         (true, 0) => "No box to fit.",
         (true, _) => "Broken to the box at spaces (auto).",
      };
      (None, text.to_string())
   }

   fn lines(&self) -> Element {
      let lines = self.fit.iter().flat_map(|fit| &fit.lines);
      let rows = lines.map(|line| {
         let note = if line.is_over() {
            format!("{} pixels wider than the box", line.width - line.box_width)
         } else if line.has_placeholders {
            "a placeholder counts nothing here: the game's text may be longer".to_string()
         } else {
            String::new()
         };
         let tone = match (line.is_over(), line.has_placeholders) {
            (true, _) => Tone::Problem,
            (false, true) => Tone::Warning,
            (false, false) => Tone::Plain,
         };
         Row::new(
            line.number.to_string(),
            [
               line.number.to_string(),
               format!("{}/{}", line.width, line.box_width),
               line.text.clone(),
            ],
         )
         .toned(tone)
         .with_cell_tip(WIDTH_COLUMN, note)
      });
      let columns = ["Line", "Width", "Text"].map(|title| (title, CellForm::Text));
      Element::table("lines", "", columns, rows.collect()).growing()
   }

   fn table_elements(&self) -> Vec<Element> {
      let table_box = self
         .table
         .as_ref()
         .map(|table| tables::box_of(&table.data()))
         .unwrap_or_else(|| Json::object([]));
      let is_there = self.table.is_some();
      let number = |name: &str| {
         table_box
            .integer(name)
            .filter(|number| (0..=BOX_MAX).contains(number))
            .unwrap_or(0)
      };
      let fonts = std::iter::once(String::new()).chain(self.fonts());
      let box_row = vec![
         choice_of(
            "box_font",
            "Box font",
            table_box.text("font").unwrap_or_default(),
            fonts,
         )
         .when(is_there),
         Element::number("box_width", "Width", number("width"), 0, BOX_MAX)
            .in_unit(" px")
            .when(is_there),
         Element::number("box_lines", "Lines", number("lines"), 0, BOX_MAX).when(is_there),
      ];
      let summary = match &self.counted {
         None => NO_TABLE.to_string(),
         Some(Counted { fit, .. }) => {
            let problem = self.desk.session.context_problem();
            format!(
               "{} authored texts checked against the box: {} lines wider ({} lines with placeholders measured \
                without them), {} texts with problems{}",
               fit.checked,
               fit.over,
               fit.with_placeholders,
               fit.problems.len(),
               problem.map(|problem| format!("; {problem}")).unwrap_or_default()
            )
         }
      };
      vec![
         Element::group(Kind::Row, "box_row", box_row),
         Element::text("summary", summary),
      ]
   }

   fn languages_section(&self) -> Element {
      let session = &self.desk.session;
      let known = asset_tables::languages(
         &session.document.data(),
         session.document.path(),
         &session.open_tables(),
      );
      let language = self.language();
      let shown = if language.is_empty() {
         EVERY_LANGUAGE_TEXT
      } else {
         &language
      };
      let tip = "The table's \"language\" (a table without one is in every language of the manifest); the build \
                 language and its fallback are set in the Manifest panel";
      let row = vec![
         Element::line("language", "This table's language", shown)
            .suggesting(std::iter::once(EVERY_LANGUAGE_TEXT.to_string()).chain(known))
            .with_tip(tip)
            .when(self.table.is_some())
            .growing(),
         Element::check("missing_only", "Missing only", self.missing_only),
      ];
      let mut elements = vec![Element::group(Kind::Row, "language_row", row)];

      if let Some(Counted { languages, .. }) = &self.counted {
         elements.push(languages.table("language_grid", self.key.as_deref()));
         elements.push(Element::text("missing", &languages.summary));
      }

      Element::section("languages", "Languages", true, elements).growing()
   }

   fn preview_pane(&self) -> Element {
      let session = &self.desk.session;
      let styles = std::iter::once(String::new()).chain(boxes::keys(&session.document.data()));
      let styles = styles.map(|key| {
         let label = if key.is_empty() {
            BARE_BOX.to_string()
         } else {
            key.clone()
         };
         (key, label)
      });
      let most = (self.screens as i64 - 1).max(0);
      let bar = vec![
         Element::choice(
            "style",
            "Style",
            self.style.as_deref().unwrap_or_default(),
            styles,
         )
         .growing(),
         Element::number("screen", "Wait", self.screen, 0, most).in_unit(format!(" of {}", self.screens)),
      ];
      Element::group(
         Kind::Scroll,
         "preview_pane",
         vec![Element::group(Kind::Row, "preview_bar", bar), picture("preview")],
      )
   }
}

/// A box without a style around lines of text.
fn bare_box(font: &CompiledFont, screen: &[Line], lines: i64, width: i64) -> Canvas {
   let pens = Pens::for_font();
   let across = width.max(1) + 2 * BARE_MARGIN;
   let down = lines * font.line_height as i64 + 2 * BARE_MARGIN;
   let mut canvas = Canvas::new(across as usize, down as usize, pens.color(pens.background));
   draw_lines(&mut canvas, font, screen, BARE_MARGIN, BARE_MARGIN, &pens);
   canvas
}

impl Panel for TextTablesPanel {
   fn id(&self) -> &'static str {
      "text_tables"
   }

   fn title(&self) -> &'static str {
      "Text tables"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn document(&self) -> Option<DocumentRef> {
      let manifest = &self.desk.session.document;
      Some(Rc::clone(self.table.as_ref().unwrap_or(manifest)))
   }

   fn shown(&mut self) {
      self.names = MarkupNames::new(&self.desk.session.context());
      self.refresh();
   }

   fn refresh(&mut self) {
      let session = Rc::clone(&self.desk.session);
      self.refs = session.table_refs();
      let paths: BTreeSet<&PathBuf> = self.refs.iter().map(|table| &table.path).collect();

      if !self.path.as_ref().is_some_and(|path| paths.contains(path)) {
         self.path = self.refs.first().map(|table| table.path.clone());
      }

      let opened = self.path.as_ref().map(|path| session.table(path)).transpose();
      self.table = opened.unwrap_or_else(|problem| {
         self.desk.say(problem.message());
         None
      });
      let keys = self.shown_keys();

      if !self.key.as_ref().is_some_and(|key| keys.contains(key)) {
         self.key = keys.first().cloned();
      }

      let styles = boxes::keys(&session.document.data());

      if self.style.as_ref().is_some_and(|style| !styles.contains(style)) {
         self.has_chosen_style = false;
      }

      if !self.has_chosen_style {
         self.style = styles.first().cloned();
      }

      self.fit = match (&self.table, self.row()) {
         (Some(table), Some(row)) => {
            let context = session.context();
            Some(tables::check_text(&context, &table.data(), table.path(), &row))
         }
         _ => None,
      };
      self.count();
      self.draw();
   }

   fn form(&self) -> Element {
      let mut middle = self.text_elements();
      middle.extend(self.table_elements());
      middle.push(self.languages_section());
      Element::group(
         Kind::Split,
         "tables_page",
         vec![
            self.list_pane().wide(LIST_WIDTH),
            Element::group(Kind::Column, "text_pane", middle).growing(),
            self.preview_pane().wide(PREVIEW_WIDTH),
         ],
      )
   }

   fn menus(&self) -> Vec<MenuItem> {
      let context = self.desk.session.context();
      vec![markup::insert_menu(&context, self.row().is_some())]
   }

   fn command(&mut self, id: &str) {
      if let Some(markup) = markup::inserted(id) {
         self.insert(markup);
      }
   }

   fn cursor_moved(&mut self, id: &str, cursor: usize) {
      if id == "text" {
         self.cursor = cursor;
      }
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = input.text().unwrap_or_default().to_string();
      let key = self.key.clone();

      match (id, key) {
         ("table", _) => {
            self.path = Some(PathBuf::from(text));
            self.key = None;
         }
         ("filter", _) => self.filter = text,
         ("texts" | "language_grid", _) => self.key = Some(text),
         ("text", _) => self.edit_text(&text),
         ("insert", Some(_)) => self.insert(&text),
         ("wrap", Some(key)) => {
            self.edit("Wrap", |data, file| tables::set_wrap(data, file, &key, &text));
         }
         ("font", Some(key)) => {
            let font = Some(text.as_str()).filter(|font| *font != BOX_FONT);
            self.edit("Font", |data, file| tables::set_text_font(data, file, &key, font));
         }
         ("box_font" | "box_width" | "box_lines", _) => self.change_box(id, &input),
         ("language", _) => {
            let text = text.trim();
            let language = Some(text).filter(|text| !text.is_empty() && *text != EVERY_LANGUAGE_TEXT);

            if self.table.is_some() && self.language() != language.unwrap_or_default() {
               self.edit("Table language", |data, file| {
                  tables::set_language(data, file, language)
               });
            }
         }
         ("missing_only", _) => self.missing_only = input.flag(),
         ("style", _) => {
            self.style = Some(text).filter(|style| !style.is_empty());
            self.has_chosen_style = true;
         }
         ("screen", _) => self.screen = input.number().unwrap_or(0),
         ("new", _) if self.table.is_some() => self.desk.ask_key(NEW, "New text", "text:NEW"),
         ("rename", Some(key)) => self.desk.ask_key(RENAME, "Rename text", &key),
         ("remove", Some(key)) if self.edit("Remove text", |data, _| tables::remove_text(data, &key)) => {
            self.key = None;
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let Some(new) = answer.name("key") else {
         return;
      };
      let others = self.other_keys();
      let is_done = match (id, self.key.clone()) {
         (NEW, _) => self.edit("New text", |data, file| {
            tables::add_text(data, file, new, "", None, &others)
         }),
         (RENAME, Some(old)) if old != new => self.edit("Rename text", |data, _| {
            tables::rename_text(data, &old, new, &others)
         }),
         _ => false,
      };

      if is_done {
         self.key = Some(new.to_string());
      }
   }
}

impl TextTablesPanel {
   /// Puts markup at the cursor of the text.
   fn insert(&mut self, markup: &str) {
      if let Some(row) = self.row().filter(|_| !markup.is_empty()) {
         let text = markup::insert(&row.text, &mut self.cursor, markup);
         self.edit_text(&text);
      }
   }

   /// Changes one part of the table's box.
   fn change_box(&mut self, id: &str, input: &Input) {
      let Some(table) = &self.table else {
         return;
      };
      let old = tables::box_of(&table.data());
      let mut font = old.text("font").map(str::to_string);
      let mut width = old.integer("width").unwrap_or(0);
      let mut lines = old.integer("lines").unwrap_or(0);
      let before = (font.clone(), width, lines);

      match id {
         "box_font" => {
            font = input.text().filter(|font| !font.is_empty()).map(str::to_string);
         }
         "box_width" => width = input.number().unwrap_or(width),
         _ => lines = input.number().unwrap_or(lines),
      }

      if before != (font.clone(), width, lines) {
         let given = |number: i64| Some(number).filter(|&number| number != 0);
         self.edit("Box", |data, file| {
            tables::set_box(data, file, font.as_deref(), given(width), given(lines))
         });
      }
   }
}
