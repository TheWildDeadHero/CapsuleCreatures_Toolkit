//! The Text boxes tab: the styles of text boxes with their window, frame, colors and arrow, and a text typed in one.

mod form;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, Panel, asset_list, buttons, choice_of, picture, state, still_there};
use super::playback::FrameBar;
use super::session::AssetSession;
use super::settings::Setting;
use crate::assets::asset_tables::font_keys;
use crate::assets::manifest::control_fonts;
use crate::compilers::assets::text_box::{MAX_ARROW_ROWS, MAX_CONTROL_FONTS};
use crate::compilers::colors::{hex_text, parse_rgb};
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::Answer;
use crate::texts::box_fields::{self, Field, FieldGroup, Limits, limits};
use crate::texts::box_preview::{self, BoxFonts};
use crate::texts::boxes::{self, ERROR_MARK, NEW_FRAME_ENTRIES, Place};
use crate::texts::drawing::{BANK_COLORS, Pens};
use crate::texts::tables;
use crate::texts::window::{KeyPolicy, Run};

/// Screen pixels per pixel of the preview and of the arrow's steps.
const PREVIEW_ZOOM: usize = 2;
const STRIP_ZOOM: usize = 4;

/// Width the preview starts with, in pixels.
const PREVIEW_WIDTH: i32 = 500;

/// Colors beside each other.
const COLORS_PER_ROW: usize = 8;

/// Fields beside each other.
const FIELDS_PER_ROW: usize = 2;

/// The text typed when none is chosen, as the list shows it.
const SAMPLE_TEXT: &str = "The quick brown fox\\njumps over the lazy dog.";

/// The frame bar's name.
const BAR: &str = "bar";

const PALETTE: &str = "palette";
const FRAME_IMAGE: &str = "image";
const ARROW_IMAGE: &str = "arrow_image";
const FRAME_ENTRIES: &str = "frame_entries";

const NEW: &str = "box.new";
const COPY: &str = "box.copy";
const RENAME: &str = "box.rename";

/// A text typed in a style, with what it was typed from.
struct Typed {
   style: Json,
   codes: Vec<u8>,
   keys: KeyPolicy,
   revision: u64,
   run: Run,
}

/// The Text boxes tab.
pub struct TextBoxesPanel {
   desk: Desk,
   key: Option<String>,
   style: Option<Json>,
   limits: Option<Limits>,
   /// The keys of the manifest's fonts.
   fonts: Vec<String>,
   /// The number and font for the font control's list.
   control_number: i64,
   control_font: String,
   control_chosen: String,
   checks: Vec<String>,
   /// The table whose texts are offered and that takes the style's box.
   table: Option<PathBuf>,
   text: String,
   keys: KeyPolicy,
   wait: i64,
   bar: FrameBar,
   typed: Option<Typed>,
}

/// The highest number of a field: what the screen allows may be less than what the engine stores.
fn highest(field: &Field, limits: &Limits) -> i64 {
   let tighter = match field.name {
      "bg" => limits.layers - 1,
      "palette_bank" => limits.banks - 1,
      "first_tile" => limits.max_tile,
      "x" | "y" => limits.map_cells - 1,
      "width" | "height" => limits.map_cells,
      _ => field.high,
   };
   field.high.min(tighter)
}

fn setting<'a>(field: &'a Field, limits: &Limits) -> Setting<'a> {
   let group = field.group.key();
   let left_out = match field.name {
      "char_block" => "(the layer's)",
      "arrow" => "(none)",
      _ => "(left out)",
   };
   Setting {
      id: format!("{group}.{}", field.name),
      label: field.name,
      tip: match field.description.as_str() {
         "" => format!("{group}.{}", field.name),
         description => format!("{group}.{}: {description}", field.name),
      },
      range: (field.low, highest(field, limits)),
      words: field.words,
      left_out: field.is_optional.then_some(left_out),
   }
}

/// The colors of pens as a manifest writes them.
fn color_texts(pens: &Pens) -> Vec<String> {
   (0..BANK_COLORS as u8)
      .map(|entry| hex_text(pens.color(entry)))
      .collect()
}

/// A palette's colors: all but the backdrop.
fn palette_of(colors: &[String]) -> Json {
   Json::array(colors[1..].iter().map(String::as_str))
}

/// The bank's colors as elements in rows.
fn color_rows(id: &str, pens: &Pens, enabled: impl Fn(usize) -> bool) -> Vec<Element> {
   let colors = color_texts(pens);
   let swatches: Vec<Element> = colors
      .iter()
      .enumerate()
      .map(|(entry, color)| {
         Element::new(Kind::Color, format!("{id}.{entry}"), entry.to_string())
            .with_value(color)
            .with_tip(format!("Entry {entry}"))
            .when(enabled(entry))
      })
      .collect();
   swatches
      .chunks(COLORS_PER_ROW)
      .enumerate()
      .map(|(row, swatches)| Element::group(Kind::Row, format!("{id}_row{row}"), swatches.to_vec()))
      .collect()
}

impl TextBoxesPanel {
   /// The tab for a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      Self {
         desk: Desk::new(session),
         key: None,
         style: None,
         limits: None,
         fonts: Vec::new(),
         control_number: 0,
         control_font: String::new(),
         control_chosen: String::new(),
         checks: Vec::new(),
         table: None,
         text: SAMPLE_TEXT.to_string(),
         keys: KeyPolicy::default(),
         wait: 0,
         bar: FrameBar::default(),
         typed: None,
      }
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn set(&mut self, place: Place, name: &str, value: Option<Json>, label: &str) -> bool {
      let Some(key) = self.key.clone() else {
         return false;
      };
      self
         .desk
         .edit(label, |data, _| boxes::set_value(data, &key, place, name, value))
         .is_some()
   }

   fn set_field(&mut self, group: FieldGroup, name: &str, input: &Input) {
      let (Some(style), Some(limits)) = (&self.style, &self.limits) else {
         return;
      };
      let Some(field) = box_fields::field(group, name) else {
         return;
      };
      let value = setting(&field, limits).value(input);

      if let Some(value) = value.filter(|value| box_fields::value(style, group, name) != *value) {
         let label = format!("{} {name}", group.key());
         self.set(
            Place::Group(group),
            name,
            Some(value).filter(|value| !value.is_null()),
            &label,
         );
      }
   }

   fn set_color(&mut self, entry: usize, color: &str) {
      let (Some(style), Some(color)) = (&self.style, parse_rgb(color)) else {
         return;
      };
      let mut colors = color_texts(&box_fields::pens(style));
      let Some(old) = colors.get_mut(entry) else {
         return;
      };
      *old = hex_text(color);

      if entry > 0 && box_fields::stored_palette(style).is_some() {
         self.set(Place::Style, PALETTE, Some(palette_of(&colors)), "Bank colour");
      } else {
         let colors = Json::array(colors.iter().map(String::as_str));
         self.set(Place::Preview, "colors", Some(colors), "Preview colour");
      }
   }

   fn set_frame_color(&mut self, entry: usize, color: &str) {
      let (Some(style), Some(color)) = (&self.style, parse_rgb(color)) else {
         return;
      };
      let mut colors = color_texts(&box_fields::frame_pens(style));

      if let Some(old) = colors.get_mut(entry).filter(|_| entry > 0) {
         *old = hex_text(color);
         self.set(
            Place::Group(FieldGroup::Frame),
            PALETTE,
            Some(palette_of(&colors)),
            "Frame colour",
         );
      }
   }

   /// The two lines of a generated frame.
   fn frame_entries(&self) -> Vec<i64> {
      let preview = self.style.as_ref().and_then(box_fields::preview_data);
      let given = preview.map_or(&[][..], |preview| preview.entries(FRAME_ENTRIES));
      let mut entries: Vec<i64> = given.iter().filter_map(Json::as_integer).collect();
      entries.extend(NEW_FRAME_ENTRIES.iter().skip(entries.len()));
      entries.truncate(NEW_FRAME_ENTRIES.len());
      entries
   }

   fn change_arrow(&mut self, id: &str, input: &Input) {
      let Some(style) = &self.style else {
         return;
      };
      let old = box_fields::arrow_image(style).cloned();
      let mut arrow = old.clone().unwrap_or_else(|| Json::object([]));
      let window = Place::Group(FieldGroup::Window);
      let text = input.text().unwrap_or_default().trim().to_string();

      match id {
         "arrow.image" if text.is_empty() => {
            if old.is_some() {
               self.set(window, ARROW_IMAGE, None, "Arrow image");
            }

            return;
         }
         "arrow.image" => arrow.set("image", text),
         "arrow.steps" => {
            let words = text.replace(',', " ");
            let steps: Result<Vec<i64>, _> = words.split_whitespace().map(str::parse).collect();
            let Ok(steps) = steps else {
               self
                  .desk
                  .say("arrow steps are numbers (image rows), e.g. 0, 1, 2, 1");
               return;
            };
            arrow.set("steps", Json::array(steps));
         }
         "arrow.delay" => arrow.set("delay", input.number().unwrap_or(0)),
         _ => arrow.set("height", input.number().unwrap_or(0)),
      }

      // The parts in the order a manifest has them; no height: the image's.
      let steps = arrow.entries("steps").to_vec();
      let steps = if steps.is_empty() { vec![0.into()] } else { steps };
      let mut changed = Json::object([
         ("image", arrow.get("image").cloned().unwrap_or(Json::Null)),
         ("steps", Json::Array(steps)),
         ("delay", arrow.integer("delay").unwrap_or(0).into()),
      ]);

      if let Some(height) = arrow.integer("height").filter(|&height| height != 0) {
         changed.set("height", height);
      }

      if Some(&changed) != old.as_ref() {
         self.set(window, ARROW_IMAGE, Some(changed), "Arrow image");
      }
   }

   fn set_control_font(&mut self, number: i64, font: Option<&str>) {
      if let Some(key) = self.key.clone() {
         self.desk.edit("Font control", |data, _| {
            boxes::set_control_font(data, &key, number, font)
         });
      }
   }

   fn migrate(&mut self) {
      let Some(done) = self
         .desk
         .edit("Text box assets", |data, _| Ok(boxes::migrate(data)))
      else {
         return;
      };
      let dropped: Vec<String> = done
         .iter()
         .filter(|style| !style.dropped.is_empty())
         .map(|style| format!("{}: {}", style.name, style.dropped.join(", ")))
         .collect();
      let dropped = if dropped.is_empty() {
         String::new()
      } else {
         format!(" (left out: {})", dropped.join("; "))
      };
      self
         .desk
         .say(format!("{} styles are text_box assets{dropped}", done.len()));

      if let Some(first) = done.first() {
         self.key = Some(first.key.clone());
      }
   }

   /// Gives the chosen table the style's box.
   fn apply_to_table(&mut self) {
      let (Some(style), Some(path)) = (&self.style, &self.table) else {
         return;
      };
      let session = Rc::clone(&self.desk.session);
      let found = session
         .table(path)
         .and_then(|table| Ok((table, boxes::fitted_box(style)?)));

      match found {
         Ok((table, (width, lines))) => {
            let own = tables::box_of(&table.data());
            let file = table.path().to_path_buf();
            self.desk.edit_in("Box from style", &table, |data| {
               tables::set_box(data, &file, own.text("font"), Some(width), Some(lines))
            });
         }
         Err(problem) => self.desk.warn("Box from style", problem.message()),
      }
   }

   // -- the text typed -----------------------------------------------------------------------------------------------

   fn codes(&self) -> Outcome<Vec<u8>> {
      let session = &self.desk.session;
      let is_chosen =
         |table: &crate::assets::asset_tables::TableRef| Some(&table.path) == self.table.as_ref();
      let text = session
         .table_text(&self.text, is_chosen)
         .unwrap_or_else(|| self.text.replace("\\n", "\n"));
      session.context().encode(&text, "preview")
   }

   fn type_text(&mut self) -> Outcome<()> {
      let session = Rc::clone(&self.desk.session);
      let Some(style) = &self.style else {
         self.typed = None;
         return Ok(());
      };
      let font = style.text("font").map(|key| session.compiled_font(key));
      let codes = match font.transpose()?.flatten() {
         Some(font) => (font, self.codes()?),
         None => {
            self.typed = None;
            return Ok(());
         }
      };
      let (font, codes) = codes;
      let revision = session.data_revision();
      let is_same = self.typed.as_ref().is_some_and(|typed| {
         typed.revision == revision
            && typed.keys == self.keys
            && typed.codes == codes
            && typed.style == *style
      });

      if is_same {
         return Ok(());
      }

      let mut controls = BTreeMap::new();

      for (number, key) in control_fonts(style) {
         match session.compiled_font(&key) {
            Ok(Some(font)) => {
               controls.insert(number, font);
            }
            Ok(None) => {}
            Err(problem) => self.desk.say(problem.message()),
         }
      }

      let run = box_preview::typing(
         style,
         &BoxFonts { font, controls },
         &codes,
         self.keys,
         &session.context().placeholder_codes()?,
         session.document.folder(),
      );
      self.typed = Some(Typed {
         style: style.clone(),
         codes,
         keys: self.keys,
         revision,
         run,
      });
      let waits = self.waits();
      self.wait = self.wait.clamp(0, waits.len() as i64 - 1);
      self.bar.stop();
      self.set_range();
      self.bar.set_frame(waits[self.wait as usize] as i64);
      Ok(())
   }

   fn set_range(&mut self) {
      let frames = self.typed.as_ref().map_or(1, |typed| typed.run.frames.len());
      self.bar.set_range(0, (frames as i64 - 1).max(0));
   }

   /// The frames a press is awaited at, and the end.
   fn waits(&self) -> Vec<usize> {
      let waits = self.typed.as_ref().map(|typed| typed.run.stops());
      waits.filter(|waits| !waits.is_empty()).unwrap_or(vec![0])
   }

   fn draw(&mut self) {
      let folder = self.desk.session.document.folder().to_path_buf();
      let frame = usize::try_from(self.bar.frame()).unwrap_or(0);
      let typed = self.typed.as_ref().map(|typed| (&typed.run, frame));
      let shown = self
         .style
         .as_ref()
         .map(|style| box_preview::picture(style, typed, &folder));

      match shown.transpose() {
         Ok(canvas) => self
            .desk
            .show("preview", canvas.map(|canvas| canvas.image), PREVIEW_ZOOM),
         Err(problem) => {
            self.desk.say(problem.message());
            self.desk.show("preview", None, PREVIEW_ZOOM);
         }
      }
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn answered(&mut self, id: &str, key: &str) -> bool {
      let like = self.key.clone();

      match id {
         NEW | COPY => {
            let is_copy = id == COPY;
            let font = self.fonts.first().cloned().filter(|_| !is_copy);
            let like = like.filter(|_| is_copy);
            let added = self.desk.edit("Add text box", |data, _| {
               boxes::add_style(data, key, font.as_deref(), like.as_deref())
            });
            added.is_some()
         }
         RENAME => self.set(Place::Style, "key", Some(key.into()), "Rename text box"),
         _ => false,
      }
   }
}

impl Panel for TextBoxesPanel {
   fn id(&self) -> &'static str {
      "text_boxes"
   }

   fn title(&self) -> &'static str {
      "Text boxes"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let session = Rc::clone(&self.desk.session);

      if self.limits.is_none() {
         match limits() {
            Ok(limits) => self.limits = Some(limits),
            Err(problem) => self.desk.say(problem.message()),
         }
      }

      let data = session.document.data();
      self.key = still_there(self.key.as_deref(), &boxes::keys(&data));
      let style = self.key.as_ref().and_then(|key| boxes::find(&data, key).ok());
      self.style = style.cloned();
      self.fonts = font_keys(&data, session.document.folder());
      drop(data);

      if !self.fonts.contains(&self.control_font) {
         self.control_font = self.fonts.first().cloned().unwrap_or_default();
      }

      let tables = session.table_refs();

      if !tables
         .iter()
         .any(|table| Some(&table.path) == self.table.as_ref())
      {
         self.table = tables.first().map(|table| table.path.clone());
      }

      let folder = session.document.folder();
      let font = self.style.as_ref().and_then(|style| style.text("font"));
      let font = font.and_then(|key| session.compiled_font(key).ok().flatten());
      let checks = self
         .style
         .as_ref()
         .map(|style| boxes::check(style, font.as_deref(), Some(&self.fonts), folder));
      self.checks = match (checks.transpose(), &self.style) {
         (Ok(Some(mut checks)), Some(style)) => {
            if checks.is_empty() {
               checks.push("The engine draws this box as shown.".to_string());
            }

            checks.push(format!("Window storage: {}", box_fields::storage(style).text()));
            checks
         }
         (Err(problem), _) => vec![format!("{ERROR_MARK} {problem}")],
         _ => vec!["No style: Add one.".to_string()],
      };
      let strip = self
         .style
         .as_ref()
         .and_then(|style| box_preview::arrow_strip(style, folder));
      self
         .desk
         .show("arrow", strip.map(|canvas| canvas.image), STRIP_ZOOM);

      if let Err(problem) = self.type_text() {
         self.typed = None;
         self.desk.say(problem.message());
      }

      self.set_range();
      self.draw();
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "boxes_page",
         vec![
            self.list_pane().wide(LIST_WIDTH),
            self.style_pane().growing(),
            self.preview_pane().wide(PREVIEW_WIDTH),
         ],
      )
   }

   fn hover_elements(&self) -> Vec<Element> {
      self.bar.moving(BAR)
   }

   fn input(&mut self, id: &str, input: Input) {
      // Playing always starts with the first letter.
      if id == "bar.play" && !self.bar.is_playing() {
         self.bar.set_frame(0);
      }

      if self.bar.input(BAR, id, &input) {
         return;
      }

      let text = input.text().unwrap_or_default().to_string();

      if let Some((group, name)) = id.split_once('.') {
         let entry = name.parse::<usize>().unwrap_or(0);

         match group {
            "bank" => self.set_color(entry, &text),
            "frame_bank" => self.set_frame_color(entry, &text),
            "arrow" if name == "none" => {
               self.set(Place::Group(FieldGroup::Window), ARROW_IMAGE, None, "Arrow image");
            }
            "arrow" => self.change_arrow(id, &input),
            "line" => {
               let mut entries = self.frame_entries();
               entries[entry.min(1)] = input.number().unwrap_or(0);
               let value = Json::array(entries);
               let preview = self.style.as_ref().and_then(box_fields::preview_data);

               if preview.and_then(|preview| preview.get(FRAME_ENTRIES)) != Some(&value) {
                  self.set(Place::Preview, FRAME_ENTRIES, Some(value), "Frame art");
               }
            }
            _ => {
               if let Some(group) = FieldGroup::of(group) {
                  self.set_field(group, name, &input);
               }
            }
         }

         return;
      }

      self.plain_input(id, &input, text);
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let Some(key) = answer.name("key") else {
         return;
      };

      match boxes::full_key(key) {
         Ok(key) => {
            if self.answered(id, &key) {
               self.key = Some(key);
            }
         }
         Err(problem) => self.desk.say(problem.message()),
      }
   }

   fn is_moving(&self) -> bool {
      self.bar.is_playing()
   }

   fn tick(&mut self, now: u64) {
      if self.bar.tick(now) {
         self.draw();
      }
   }

   fn hidden(&mut self) {
      self.bar.stop();
   }
}

impl TextBoxesPanel {
   /// Takes what the user did with an element that belongs to no group.
   fn plain_input(&mut self, id: &str, input: &Input, text: String) {
      let frame = Place::Group(FieldGroup::Frame);

      match (id, &self.style, self.key.clone()) {
         ("styles", _, _) => {
            self.key = Some(text);
            self.typed = None;
         }
         ("new", _, _) => self.desk.ask_key(NEW, "New text box style", "text_box:MESSAGE"),
         ("copy", _, Some(key)) => {
            self
               .desk
               .ask_key(COPY, "Copy text box style", &format!("{key}_COPY"));
         }
         ("rename", _, Some(key)) => self.desk.ask_key(RENAME, "Rename text box style", &key),
         ("remove", _, Some(key)) => {
            let removed = self
               .desk
               .edit("Remove text box", |data, _| boxes::remove_style(data, &key));

            if removed.is_some() {
               self.key = None;
            }
         }
         ("migrate", _, _) => self.migrate(),
         ("font", Some(style), _) => {
            if style.text("font").unwrap_or_default() != text {
               let font = Some(text).filter(|font| !font.is_empty()).map(Json::from);
               self.set(Place::Style, "font", font, "Font");
            }
         }
         ("control_number", _, _) => self.control_number = input.number().unwrap_or(0),
         ("control_font", _, _) => self.control_font = text,
         ("controls", _, _) => self.control_chosen = text,
         ("control_set", _, _) if !self.control_font.is_empty() => {
            let font = self.control_font.clone();
            self.set_control_font(self.control_number, Some(&font));
         }
         ("control_remove", _, _) => {
            if let Ok(number) = self.control_chosen.parse() {
               self.set_control_font(number, None);
               self.control_chosen.clear();
            }
         }
         ("stored", Some(style), _) => {
            let colors = color_texts(&box_fields::pens(style));
            let palette = input.flag().then(|| palette_of(&colors));
            self.set(Place::Style, PALETTE, palette, "Palette");
         }
         ("frame_own", Some(style), _) => {
            let colors = color_texts(&box_fields::pens(style));
            let palette = input.flag().then(|| palette_of(&colors));
            self.set(frame, PALETTE, palette, "Frame palette");
         }
         ("frame_image", Some(style), _) => {
            let image = Some(text.trim())
               .filter(|text| !text.is_empty())
               .map(str::to_string);

            if box_fields::frame_image(style) != image {
               self.set(frame, FRAME_IMAGE, image.map(Json::from), "Frame image");
            }
         }
         ("table", _, _) => self.table = Some(PathBuf::from(text)),
         ("apply", _, _) => self.apply_to_table(),
         ("text", _, _) => self.text = text,
         ("key_policy", _, _) => self.keys = KeyPolicy::of(&text).unwrap_or_default(),
         ("wait", _, _) => {
            let waits = self.waits();
            let wait = input.number().unwrap_or(0).clamp(0, waits.len() as i64 - 1);
            self.wait = wait;
            self.bar.stop();
            self.bar.set_frame(waits[wait as usize] as i64);
         }
         _ => {}
      }
   }
}
