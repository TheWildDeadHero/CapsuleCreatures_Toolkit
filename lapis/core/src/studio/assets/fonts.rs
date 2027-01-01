//! The Fonts tab: the glyphs of a proportional font painted pixel by pixel, its measures, and a sample line.

use std::path::PathBuf;
use std::rc::Rc;

use super::desk::{Desk, Panel, buttons, picture, state};
use super::picture_view::{Hit, Over};
use super::session::AssetSession;
use crate::compilers::PixelImage;
use crate::compilers::colors::Rgb;
use crate::compilers::font_compiler::{CELL_WIDTH_STEP, MAX_CELL, MAX_METRIC};
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::studio::canvas::Paint;
use crate::studio::form::{CellForm, Element, Input, Kind, Picture, Row};
use crate::studio::page::{Answer, Ask};
use crate::texts::drawing::{Pens, render_text};
use crate::texts::fonts::{self, GLYPH_HEIGHT, GlyphRow};

/// What the pixels of a glyph can be.
const PIXEL_NAMES: [&str; 4] = ["transparent", "ink", "shadow", "fill"];

/// The colors they are shown in.
const PIXEL_COLORS: [Rgb; 4] = [[232, 232, 236], [40, 40, 48], [150, 150, 160], [255; 3]];

/// Screen pixels per pixel of the painted glyph, the glyphs beside each other, and the sample.
const EDIT_ZOOM: usize = 16;
const ICON_ZOOM: usize = 2;
const PREVIEW_ZOOM: usize = 3;

/// Percent by which pixels that never show are darker.
const DARKER: u16 = 115;

const WIDTH_LINE: Paint = Paint(0xFFD0_4040);
const HEIGHT_LINE: Paint = Paint(0xFF30_70D0);
const GRID_LINE: Paint = Paint(0xFFB0_B0B8);

const SAMPLE_TEXT: &str = "The quick brown fox jumps over the lazy dog.";

/// Pixels around the sample.
const PREVIEW_MARGIN: i64 = 2;

/// Missing characters that are named.
const MISSING_SHOWN: usize = 80;

/// Widths the panes start with, in pixels.
const GLYPHS_WIDTH: i32 = 420;
const SETTINGS_WIDTH: i32 = 340;

const NO_FONT: &str = "This manifest names no proportional font (a font asset or a table's font).";

const ADD: &str = "fonts.add";

/// The Fonts tab.
pub struct FontsPanel {
   desk: Desk,
   refs: Vec<(String, PathBuf)>,
   path: Option<PathBuf>,
   font: Option<DocumentRef>,
   glyphs: Vec<GlyphRow>,
   /// The pictures of the glyphs.
   icons: Vec<Picture>,
   key: Option<String>,
   /// What the mouse paints.
   value: usize,
   /// The rows while the mouse paints.
   stroke: Option<Vec<String>>,
   sample: String,
   problem: Option<String>,
   missing: String,
}

/// A glyph as it is painted; pixels that never show are darker.
fn draw_glyph(image: &mut PixelImage, (left, top): (usize, usize), glyph: &GlyphRow, drawn_rows: i64) {
   for (y, row) in glyph.rows.iter().enumerate() {
      for (x, digit) in row.chars().enumerate() {
         let value = digit.to_digit(10).map_or(0, |digit| digit as usize);
         let color = PIXEL_COLORS.get(value).unwrap_or(&PIXEL_COLORS[0]);
         let is_shown = (x as i64) < glyph.width && (y as i64) < drawn_rows;
         let shade = |part: u8| (u16::from(part) * 100 / DARKER) as u8;
         let color = if is_shown { *color } else { color.map(shade) };
         image.set(left + x, top + y, color);
      }
   }
}

impl FontsPanel {
   /// The tab for a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      Self {
         desk: Desk::new(session),
         refs: Vec::new(),
         path: None,
         font: None,
         glyphs: Vec::new(),
         icons: Vec::new(),
         key: None,
         value: 1,
         stroke: None,
         sample: SAMPLE_TEXT.to_string(),
         problem: None,
         missing: String::new(),
      }
   }

   fn edit(&mut self, label: &str, change: impl FnOnce(&mut Json) -> Outcome<()>) -> bool {
      let Some(font) = self.font.clone() else {
         return false;
      };
      self.desk.edit_in(label, &font, change).is_some()
   }

   fn glyph(&self) -> Option<&GlyphRow> {
      let key = self.key.as_ref()?;
      self.glyphs.iter().find(|glyph| glyph.key == *key)
   }

   /// The columns and rows of a cell.
   fn cell(&self) -> (i64, i64) {
      self
         .font
         .as_ref()
         .map(|font| fonts::cell(&font.data()))
         .unwrap_or_default()
   }

   fn drawn_rows(&self) -> i64 {
      self
         .font
         .as_ref()
         .map_or(0, |font| fonts::drawn_rows(&font.data()))
   }

   // -- pictures -----------------------------------------------------------------------------------------------------

   /// A glyph as the list shows it.
   fn icon(glyph: &GlyphRow, drawn_rows: i64) -> Picture {
      let width = glyph.rows.iter().map(String::len).max().unwrap_or(0);
      let mut image = PixelImage::new(width.max(1), glyph.rows.len().max(1));
      draw_glyph(&mut image, (0, 0), glyph, drawn_rows);

      Picture::from(image.enlarged(ICON_ZOOM))
   }

   fn draw_glyph(&mut self) {
      let Some(mut glyph) = self.glyph().cloned() else {
         self.desk.show("glyph", None, EDIT_ZOOM);
         self.desk.show_over("glyph", Vec::new());
         return;
      };

      if let Some(rows) = &self.stroke {
         glyph.rows.clone_from(rows);
      }

      let drawn = self.drawn_rows();
      let height = glyph.rows.len();
      let width = glyph.rows.iter().map(String::len).max().unwrap_or(0);
      let mut image = PixelImage::new(width.max(1), height.max(1));
      draw_glyph(&mut image, (0, 0), &glyph, drawn);
      let (width, height) = (width as i64, height as i64);
      let mut over: Vec<Over> = (0..=width)
         .map(|x| Over::Line((x, 0, 0, height), GRID_LINE))
         .chain((0..=height).map(|y| Over::Line((0, y, width, 0), GRID_LINE)))
         .collect();
      over.push(Over::Line((glyph.width, 0, 0, height), WIDTH_LINE));

      if drawn < height {
         over.push(Over::Line((0, drawn, width, 0), HEIGHT_LINE));
      }

      self.desk.show("glyph", Some(image), EDIT_ZOOM);
      self.desk.show_over("glyph", over);
   }

   fn draw_sample(&mut self) {
      let page = self.desk.session.page();
      let drawn = self.font.as_ref().map(|font| -> Outcome<PixelImage> {
         let compiled = fonts::compile(font, &page)?;
         let codes = page.encode_text(&self.sample, "preview", None)?;
         Ok(render_text(&compiled, &codes, &Pens::for_font(), PREVIEW_MARGIN).image)
      });
      let image = match drawn.transpose() {
         Ok(image) => image,
         Err(problem) => {
            self.desk.say(problem.message());
            None
         }
      };
      self.desk.show("sample", image, PREVIEW_ZOOM);
   }

   fn paint(&mut self, x: i64, y: i64) {
      let digit = char::from_digit(self.value as u32, 10).unwrap_or('0');
      let place = usize::try_from(x).ok().zip(usize::try_from(y).ok());
      let row = self.stroke.as_mut().zip(place);
      let row = row.and_then(|(rows, (x, y))| Some((rows.get_mut(y)?, x)));

      if let Some((row, x)) = row
         && row.chars().nth(x).is_some_and(|old| old != digit)
      {
         *row = row
            .chars()
            .enumerate()
            .map(|(at, old)| if at == x { digit } else { old })
            .collect();
         self.draw_glyph();
      }
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn glyphs_pane(&self) -> Element {
      let path_key = |path: &PathBuf| path.to_string_lossy().into_owned();
      let fonts = self.refs.iter().map(|(label, path)| {
         let name = path.file_name().unwrap_or_default().to_string_lossy();
         (path_key(path), format!("{label} ({name})"))
      });
      let rows = self.glyphs.iter().zip(&self.icons).map(|(glyph, icon)| {
         let code = glyph.code.map_or("--".to_string(), |code| format!("{code:02X}"));
         let tip = format!("{}: code {code}, width {}", repr_text(&glyph.key), glyph.width);

         Row::new(&glyph.key, [glyph.key.clone(), code, glyph.width.to_string()])
            .pictured(icon.clone())
            .with_tip(tip)
      });
      let columns = ["Glyph", "Code", "Width"].map(|title| (title, CellForm::Text));
      let chosen = self.path.as_ref().map(path_key).unwrap_or_default();
      Element::group(
         Kind::Column,
         "glyphs_pane",
         vec![
            Element::choice("font", "Font", chosen, fonts),
            Element::table(
               "glyph_list",
               self.key.as_deref().unwrap_or_default(),
               columns,
               rows.collect(),
            )
            .growing(),
         ],
      )
   }

   fn glyph_pane(&self) -> Element {
      let label = self.glyph().map(|glyph| {
         let code = glyph.code.map_or(", no code in the page".to_string(), |code| {
            format!(", code 0x{code:02X}")
         });
         format!("Glyph {}{code}", repr_text(&glyph.key))
      });
      let values = PIXEL_NAMES
         .iter()
         .enumerate()
         .map(|(value, name)| (value.to_string(), format!("{value} {name}")));
      let width = self.glyph().map_or(0, |glyph| glyph.width);
      Element::group(
         Kind::Column,
         "glyph_pane",
         vec![
            Element::text("glyph_label", label.unwrap_or_default()),
            Element::choice("value", "Paint", self.value.to_string(), values),
            Element::group(Kind::Scroll, "glyph_scroll", vec![picture("glyph")]).growing(),
            Element::group(
               Kind::Row,
               "width_row",
               vec![
                  Element::number("width", "Width", width, 0, MAX_METRIC).when(self.glyph().is_some()),
                  buttons(
                     "glyph_buttons",
                     [("add", "Add glyph...", ""), ("remove", "Remove glyph", "")],
                  ),
               ],
            ),
         ],
      )
   }

   fn settings_pane(&self) -> Element {
      let nothing = Json::object([]);
      let held = self.font.as_ref().map(|font| font.data());
      let data = held.as_deref().unwrap_or(&nothing);
      let is_there = self.font.is_some();
      let (width, height) = self.cell();
      let name = &self.desk.session.page().id;
      let well = if is_there {
         let count = self.glyphs.len();
         format!("Compiles for the code page {}: {count} glyphs.", repr_text(name))
      } else {
         NO_FONT.to_string()
      };
      let problem = self
         .problem
         .as_ref()
         .map(|problem| format!("Does not compile: {problem}"));
      let height_tip = "The rows of each glyph a text window draws (the handheld games' glyph height); \
                        rows below it stay in the font but never show";
      let metric = |name: &str, usual: i64| data.integer(name).unwrap_or(usual);
      Element::group(
         Kind::Scroll,
         "font_pane",
         vec![
            Element::number("cell_width", "Cell width", width, CELL_WIDTH_STEP, MAX_CELL)
               .in_steps(CELL_WIDTH_STEP)
               .when(is_there),
            Element::number("cell_height", "Cell height", height, 1, MAX_CELL).when(is_there),
            Element::number(
               "line_height",
               "Line height",
               metric("line_height", height),
               0,
               MAX_METRIC,
            )
            .when(is_there),
            Element::number(
               "letter_spacing",
               "Letter spacing",
               metric("letter_spacing", 0),
               0,
               MAX_METRIC,
            )
            .when(is_there),
            Element::number(GLYPH_HEIGHT, "Glyph height", fonts::glyph_height(data), 0, height)
               .lowest_as("whole cell")
               .with_tip(height_tip)
               .when(is_there),
            state("verdict", problem.as_deref(), &well),
            Element::text("missing", &self.missing),
            Element::line("sample_text", "Preview", &self.sample),
            picture("sample"),
         ],
      )
   }

   fn metric_changed(&mut self, name: &str, value: i64) {
      let Some(font) = &self.font else {
         return;
      };
      let usual = (name == GLYPH_HEIGHT).then_some(0);

      if font.data().integer(name).or(usual) != Some(value) {
         let mut label = name.replace('_', " ");
         label[..1].make_ascii_uppercase();
         self.edit(&label, |data| fonts::set_metric(data, name, value));
      }
   }
}

impl Panel for FontsPanel {
   fn id(&self) -> &'static str {
      "fonts"
   }

   fn title(&self) -> &'static str {
      "Fonts"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn document(&self) -> Option<DocumentRef> {
      let manifest = &self.desk.session.document;
      Some(Rc::clone(self.font.as_ref().unwrap_or(manifest)))
   }

   fn refresh(&mut self) {
      let session = Rc::clone(&self.desk.session);
      self.refs = session.font_refs();
      let is_there = |path: &PathBuf| self.refs.iter().any(|(_, known)| known == path);

      if !self.path.as_ref().is_some_and(is_there) {
         self.path = self.refs.first().map(|(_, path)| path.clone());
      }

      let opened = self.path.as_ref().map(|path| session.font(path)).transpose();
      self.font = opened.unwrap_or_else(|problem| {
         self.desk.say(problem.message());
         None
      });
      let page = session.page();
      self.glyphs.clear();
      self.icons.clear();
      self.problem = None;
      self.missing.clear();

      if let Some(font) = &self.font {
         self.glyphs = fonts::glyph_rows(&font.data(), &page);
         let drawn = fonts::drawn_rows(&font.data());
         self.icons = self.glyphs.iter().map(|glyph| Self::icon(glyph, drawn)).collect();
         self.problem = fonts::compile(font, &page)
            .err()
            .map(|problem| problem.message().to_string());
         let missing: String = fonts::missing_characters(&font.data(), &page).concat();
         let missing: String = missing.chars().take(MISSING_SHOWN).collect();
         let shown = if missing.is_empty() { "none" } else { &missing };
         self.missing = format!("Page characters without a glyph: {shown}");
      }

      if self.glyph().is_none() {
         self.key = self.glyphs.first().map(|glyph| glyph.key.clone());
      }

      self.draw_glyph();
      self.draw_sample();
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "fonts_page",
         vec![
            self.glyphs_pane().wide(GLYPHS_WIDTH),
            self.glyph_pane().growing(),
            self.settings_pane().wide(SETTINGS_WIDTH),
         ],
      )
   }

   fn hit(&mut self, view: &str, hit: Hit) {
      match (view, hit) {
         ("glyph", Hit::Press(_, x, y)) => {
            self.stroke = self.glyph().map(|glyph| glyph.rows.clone());
            self.paint(x, y);
         }
         ("glyph", Hit::Drag(_, x, y)) => self.paint(x, y),
         ("glyph", Hit::Release) => {
            let old = self.glyph().map(|glyph| glyph.rows.clone());
            let (stroke, key) = (self.stroke.take(), self.key.clone());

            if let (Some(rows), Some(key)) = (stroke, key)
               && old.as_ref() != Some(&rows)
            {
               self.edit("Paint glyph", |data| fonts::set_rows(data, &key, &rows));
               self.refresh();
            }
         }
         ("glyph", Hit::Cancel) => {
            self.stroke = None;
            self.draw_glyph();
         }
         _ => {}
      }
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = input.text().unwrap_or_default().to_string();
      let number = input.number();

      match (id, number, self.key.clone()) {
         ("font", _, _) => {
            self.path = Some(PathBuf::from(text));
            self.key = None;
         }
         ("glyph_list", _, _) => self.key = Some(text),
         ("value", Some(value), _) => {
            self.value = usize::try_from(value).unwrap_or(0).min(PIXEL_NAMES.len() - 1);
         }
         ("width", Some(width), Some(key)) => {
            if self.glyph().is_some_and(|glyph| glyph.width != width) {
               self.edit("Glyph width", |data| fonts::set_width(data, &key, width));
            }
         }
         ("cell_width" | "cell_height", Some(number), _) => {
            let old = self.cell();
            let size = if id == "cell_width" {
               (number, old.1)
            } else {
               (old.0, number)
            };

            if size != old {
               self.edit("Cell", |data| fonts::set_cell(data, size.0, size.1));
            }
         }
         ("line_height" | "letter_spacing" | GLYPH_HEIGHT, Some(value), _) => {
            self.metric_changed(id, value);
         }
         ("sample_text", _, _) => self.sample = text,
         ("add", _, _) if self.font.is_some() => {
            let line = Element::line("key", "Character (or a named glyph's key):", "");
            self.desk.ask(Ask::form(ADD, "New glyph", "OK", vec![line]));
         }
         ("remove", _, Some(key)) if self.edit("Remove glyph", |data| fonts::remove_glyph(data, &key)) => {
            self.key = None;
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      // A space is a character too: the answer is taken as it is.
      let key = answer.value("key").filter(|key| !key.is_empty());

      if let (ADD, Some(key)) = (id, key)
         && self.edit("Add glyph", |data| fonts::add_glyph(data, key, None))
      {
         self.key = Some(key.to_string());
      }
   }
}
