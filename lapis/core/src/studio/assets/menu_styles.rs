//! The Menu styles tab: the menus of text box styles, tried with options and keys as the engine runs them.

use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, Panel, buttons, choice_of, picture, state};
use super::playback::FrameBar;
use super::session::AssetSession;
use super::settings::Setting;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::studio::form::{Element, Input, Kind, Row};
use crate::texts::box_fields::window_number;
use crate::texts::boxes::{self, ERROR_MARK};
use crate::texts::menu_run::{self, MenuRun};
use crate::texts::menus::{self, KINDS, MenuField, MenuFieldKind, YES_NO_ITEMS};

/// Screen pixels per pixel of the preview.
const PREVIEW_ZOOM: usize = 2;

/// Width the preview starts with, in pixels.
const PREVIEW_WIDTH: i32 = 560;

/// Stands behind the keys of styles with a menu.
const MENU_MARK: &str = "  (menu)";

/// Fields and keys beside each other.
const FIELDS_PER_ROW: usize = 2;
const KEYS_PER_ROW: usize = 6;

/// Buttons that press a key in the preview: their text and the word of the key.
const KEY_BUTTONS: [(&str, &str); 7] = [
   ("Up", "up"),
   ("Down", "down"),
   ("Left", "left"),
   ("Right", "right"),
   ("A", "a"),
   ("B", "b"),
   ("Start", "start"),
];

/// Holds Down long enough to see it repeat.
const HOLD_DOWN: &str = "down*60";

/// Highest number of a preview's setting.
const PREVIEW_MOST: i64 = 255;

/// Begins the key of a text in an option.
const TEXT_PREFIX: &str = "text:";

/// The frame bar's name.
const BAR: &str = "bar";

/// Begins the names of the menu's fields, of the keys that cancel, of preview settings and of key buttons.
const FIELD: &str = "field.";
const CANCEL_KEY: &str = "cancel_key.";
const PREVIEW: &str = "try.";
const PRESS: &str = "press.";

/// The Menu styles tab.
pub struct MenuStylesPanel {
   desk: Desk,
   key: Option<String>,
   style: Option<Json>,
   checks: Vec<String>,
   summary: String,
   run: Option<TriedMenu>,
   bar: FrameBar,
}

/// A menu that was run, with what it was run from.
struct TriedMenu {
   style: Json,
   revision: u64,
   run: MenuRun,
}

fn setting(field: &MenuField) -> Setting<'_> {
   Setting {
      id: format!("{FIELD}{}", field.name),
      label: field.name,
      tip: match field.description.as_str() {
         "" => format!("menu.{}", field.name),
         description => format!("menu.{}: {description}", field.name),
      },
      range: (field.low, field.high),
      words: field.words,
      left_out: field.default.is_null().then_some("(none)"),
   }
}

impl MenuStylesPanel {
   /// The tab for a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      Self {
         desk: Desk::new(session),
         key: None,
         style: None,
         checks: Vec::new(),
         summary: String::new(),
         run: None,
         bar: FrameBar::default(),
      }
   }

   fn has_menu(&self) -> bool {
      self.style.as_ref().is_some_and(menus::has_menu)
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn set_menu(&mut self, on: bool) {
      if let Some(key) = self.key.clone() {
         let label = if on { "Menu" } else { "Remove menu" };
         self.desk.edit(label, |data, _| menus::set_menu(data, &key, on));
      }
   }

   fn set_field(&mut self, name: &str, value: Json) {
      let (Some(style), Some(key)) = (&self.style, self.key.clone()) else {
         return;
      };

      if menus::value(style, name) != value {
         self.desk.edit(&format!("menu {name}"), |data, _| {
            let value = Some(value).filter(|value| !value.is_null());
            menus::set_value(data, &key, name, value)
         });
      }
   }

   fn set_preview(&mut self, name: &str, value: Json) {
      if let Some(key) = self.key.clone() {
         self.desk.edit(&format!("Menu preview {name}"), |data, _| {
            menus::set_preview(data, &key, name, Some(value))
         });
      }
   }

   fn change_field(&mut self, name: &str, input: &Input) {
      let Some(field) = menus::field(name) else {
         return;
      };
      let value = match field.kind {
         MenuFieldKind::Sprite => {
            let key = input.text().unwrap_or_default().trim();
            Some(if key.is_empty() { Json::Null } else { key.into() })
         }
         _ => setting(&field).value(input),
      };

      if let Some(value) = value {
         self.set_field(name, value);
      }
   }

   fn change_cancel(&mut self, name: &str, is_on: bool) {
      let fields = menus::fields();
      let Some(field) = fields.iter().find(|field| field.kind == MenuFieldKind::Keys) else {
         return;
      };
      let chosen = self.cancel_keys(field.name);
      let keys = field.words.iter().filter(|word| {
         if **word == name {
            is_on
         } else {
            chosen.iter().any(|chosen| chosen == *word)
         }
      });
      let keys = Json::array(keys.copied());
      self.set_field(field.name, keys);
   }

   fn cancel_keys(&self, field: &str) -> Vec<String> {
      let value = self.style.as_ref().map(|style| menus::value(style, field));
      let keys = value.as_ref().and_then(Json::as_array);
      keys.into_iter().flatten().map(plain).collect()
   }

   fn preview(&self) -> Json {
      let nothing = Json::object([]);
      menus::preview_data(self.style.as_ref().unwrap_or(&nothing))
   }

   fn script(&self) -> String {
      self.preview().text("script").unwrap_or_default().to_string()
   }

   fn press_key(&mut self, word: &str) {
      if self.style.is_some() {
         let script = format!("{} {word}", self.script());
         self.set_preview("script", script.trim().into());
      }
   }

   fn change_preview(&mut self, name: &str, input: &Input) {
      let number = || input.number().unwrap_or(0).into();
      let value: Json = match name {
         "kind" | "script" => input.text().unwrap_or_default().into(),
         "items" => {
            let text = input.text().unwrap_or_default();
            let items = text.lines().map(str::trim).filter(|item| !item.is_empty());
            Json::array(items)
         }
         "cancel" | "fit" => input.flag().into(),
         "repeat_start" | "repeat_every" => {
            let mut repeat: Vec<Json> = self.preview().entries("repeat").to_vec();
            repeat.resize(2, 0.into());
            repeat[usize::from(name == "repeat_every")] = number();
            self.set_preview("repeat", Json::Array(repeat));
            return;
         }
         _ => number(),
      };

      if self.preview().get(name) != Some(&value) {
         self.set_preview(name, value);
      }
   }

   // -- the menu in the preview --------------------------------------------------------------------------------------

   fn item_codes(&self, items: &[String]) -> Outcome<Vec<Vec<u8>>> {
      let session = &self.desk.session;
      let context = session.context();
      items
         .iter()
         .map(|item| {
            let stem = item.strip_prefix(TEXT_PREFIX).map(|key| {
               let stem = key.split('.').next().unwrap_or_default();
               std::ffi::OsString::from(stem)
            });
            let text = stem.and_then(|stem| {
               session.table_text(item, |table| table.path.file_stem() == Some(stem.as_os_str()))
            });
            context.encode(text.as_ref().unwrap_or(item), "menu option")
         })
         .collect()
   }

   /// Runs the menu when something of it changed. The error says why it cannot.
   fn try_menu(&mut self) -> Outcome<()> {
      let session = Rc::clone(&self.desk.session);
      let Some(style) = self.style.as_ref().filter(|style| menus::has_menu(style)) else {
         self.run = None;
         self.checks = vec![if self.style.is_none() {
            "No style: add one on the Text boxes tab.".to_string()
         } else {
            "This style has no menu: Give menu.".to_string()
         }];
         return Ok(());
      };
      let folder = session.document.folder();
      let font = style.text("font").map(|key| session.compiled_font(key));
      let font = font.transpose().unwrap_or_else(|problem| {
         self.desk.say(problem.message());
         None
      });
      self.checks = boxes::check(style, font.as_ref().and_then(Option::as_deref), None, folder)?;
      let Some(font) = font.flatten() else {
         self.run = None;
         self.summary = "No preview: the style's font is no font of this manifest.".to_string();
         return Ok(());
      };
      let revision = session.data_revision();
      let is_same = |tried: &TriedMenu| tried.revision == revision && tried.style == *style;

      if !self.run.as_ref().is_some_and(is_same) {
         let preview = menus::preview_data(style);
         let mut items: Vec<String> = preview.entries("items").iter().map(plain).collect();

         if preview.text("kind") == Some(KINDS[1]) && items.is_empty() {
            items.extend(YES_NO_ITEMS.map(str::to_string));
         }

         self.run = None;
         let codes = self.item_codes(&items)?;
         let run = menu_run::run(style, &font, codes, &Default::default(), folder)?;
         let last = run.frames.len() as i64 - 1;
         self.run = Some(TriedMenu {
            style: style.clone(),
            revision,
            run,
         });
         self.bar.stop();
         self.bar.set_range(0, last.max(0));
         self.bar.set_frame(last);
      }

      if let Some(tried) = &self.run {
         self.checks = boxes::check(&tried.run.style, Some(font.as_ref()), None, folder)?;
         self.summary = tried.run.describe();
      }

      Ok(())
   }

   fn draw(&mut self) {
      let folder = self.desk.session.document.folder().to_path_buf();
      let shown = self
         .run
         .as_ref()
         .map(|tried| menu_run::picture(&tried.run, self.bar.frame(), &folder));

      match shown.transpose() {
         Ok(canvas) => self
            .desk
            .show("preview", canvas.map(|canvas| canvas.image), PREVIEW_ZOOM),
         Err(problem) => self.desk.say(problem.message()),
      }
   }

   fn cursor_text(&self) -> String {
      let frame = self.bar.frame();
      let cursor = self.run.as_ref().and_then(|tried| {
         let cursors = &tried.run.cursors;
         cursors.get(tried.run.frame_at(frame))
      });
      cursor
         .map(|cursor| format!("cursor {cursor}"))
         .unwrap_or_default()
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn list_pane(&self) -> Element {
      let data = self.desk.session.document.data();
      let rows = boxes::styles(&data).map(|style| {
         let key = style.text("key").unwrap_or_default();
         let mark = if menus::has_menu(style) { MENU_MARK } else { "" };
         Row::new(key, [format!("{key}{mark}")])
      });
      Element::group(
         Kind::Column,
         "list_pane",
         vec![
            Element::heading("styles_heading", "Text box styles"),
            Element::rows("styles", self.key.as_deref().unwrap_or_default(), rows.collect()).growing(),
            buttons(
               "menu_buttons",
               [
                  (
                     "give",
                     "Give menu",
                     "The style gets a menu (every setting at its default)",
                  ),
                  ("take", "Remove menu", "The style's menu is taken out"),
               ],
            ),
         ],
      )
   }

   fn menu_pane(&self) -> Element {
      let nothing = Json::object([]);
      let style = self.style.as_ref().unwrap_or(&nothing);
      let is_on = self.has_menu();
      let fields = menus::fields();
      let mut elements = Vec::new();

      if fields.is_empty() {
         elements.push(Element::text(
            "no_menus",
            "The engine has no menu styles (they came with a newer engine).",
         ));
      }

      let of_fields: Vec<Element> = fields
         .iter()
         .filter(|field| field.kind != MenuFieldKind::Keys)
         .map(|field| {
            let value = menus::value(style, field.name);
            let setting = setting(field);

            if field.kind != MenuFieldKind::Sprite {
               return setting.element(&value, is_on).growing();
            }

            Element::line(setting.id, field.name, value.as_text().unwrap_or_default())
               .with_tip(format!("{} (a sprite asset: sprite:NAME)", setting.tip))
               .with_hint("(none: no arrows)")
               .when(is_on)
               .growing()
         })
         .collect();
      let mut rows: Vec<Element> = of_fields
         .chunks(FIELDS_PER_ROW)
         .enumerate()
         .map(|(row, fields)| Element::group(Kind::Row, format!("fields_{row}"), fields.to_vec()))
         .collect();

      if let Some(cancel) = fields.iter().find(|field| field.kind == MenuFieldKind::Keys) {
         let chosen = self.cancel_keys(cancel.name);
         let checks: Vec<Element> = cancel
            .words
            .iter()
            .map(|word| {
               let is_chosen = chosen.iter().any(|chosen| chosen == word);
               Element::check(format!("{CANCEL_KEY}{word}"), *word, is_chosen).when(is_on)
            })
            .collect();
         let lines = checks
            .chunks(KEYS_PER_ROW)
            .enumerate()
            .map(|(row, checks)| Element::group(Kind::Row, format!("cancel_{row}"), checks.to_vec()));
         rows.push(Element::section(
            "cancel_keys",
            format!("{}: {}", cancel.name, cancel.description),
            true,
            lines.collect(),
         ));
      }

      elements.push(Element::section("menu", "Menu (ui::MenuStyle)", true, rows));
      let is_wrong = self.checks.iter().any(|check| check.starts_with(ERROR_MARK));
      let checks = if self.checks.is_empty() {
         "The engine draws this menu as shown.".to_string()
      } else {
         self.checks.join("\n")
      };
      elements.push(state("checks", is_wrong.then_some(&checks), &checks));
      Element::group(Kind::Scroll, "menu_pane", elements)
   }

   fn try_pane(&self) -> Element {
      let preview = self.preview();
      let is_on = self.has_menu();
      let id = |name: &str| format!("{PREVIEW}{name}");
      let number = |name: &str, label: &str, usual: i64, least: i64| {
         let value = preview.integer(name).unwrap_or(usual);
         Element::number(id(name), label, value, least, PREVIEW_MOST).when(is_on)
      };
      let flag = |name: &str, usual: bool| preview.get(name).map_or(usual, Json::is_true);
      let has_no_size = self.style.as_ref().is_none_or(|style| {
         let size = window_number(style, "width") * window_number(style, "height");
         size <= 1
      });
      let repeat = preview.entries("repeat");
      let repeated = |at: usize| repeat.get(at).and_then(Json::as_integer).unwrap_or(0);
      let items: Vec<String> = preview.entries("items").iter().map(plain).collect();
      let mut list = Element::new(Kind::Lines, id("items"), "Options");
      list.value = items.join("\n");
      let list = list.when(is_on).with_tip(
         "The menu's options (the caller's, ui::Options::items): a line is a text, or text:KEY for that text of the \
          manifest's tables",
      );
      let list = list.with_hint("one option per line; text:KEY shows a text of the manifest's tables");
      let kind = preview.text("kind").unwrap_or_default();
      let row = |id: &str, elements: Vec<Element>| Element::group(Kind::Row, id, elements);
      let mut presses: Vec<Element> = KEY_BUTTONS
         .iter()
         .map(|(label, word)| {
            let tip = format!("Press {label} (adds `{word}` to the keys)");
            Element::button(format!("{PRESS}{word}"), *label, tip).when(is_on)
         })
         .collect();
      presses.push(
         Element::button(
            format!("{PRESS}{HOLD_DOWN}"),
            "Hold down",
            "Hold Down long enough to see the repeat",
         )
         .when(is_on),
      );
      presses.push(Element::button("clear", "Clear", "").when(is_on));
      Element::group(
         Kind::Scroll,
         "try_pane",
         vec![
            row(
               "try_row",
               vec![
                  choice_of(&id("kind"), "Kind", kind, KINDS).when(is_on),
                  number("columns", "Columns", 1, 1),
                  number("shown", "Rows shown", 0, 0),
                  number("cursor", "Cursor", 0, 0),
               ],
            ),
            row(
               "answer_row",
               vec![
                  Element::check(id("cancel"), "cancel answers", flag("cancel", true)).when(is_on),
                  Element::check(id("fit"), "fit window", flag("fit", has_no_size))
                     .with_tip(
                        "Size the window to the options (a game sizes a menu box per menu); off: the style's",
                     )
                     .when(is_on),
               ],
            ),
            list,
            row(
               "keys_row",
               vec![
                  Element::number(
                     id("repeat_start"),
                     "Repeat (start, every)",
                     repeated(0),
                     0,
                     PREVIEW_MOST,
                  )
                  .with_tip(
                     "ui::Repeat::start: frames the same keys are held before the first repeat (0: none)",
                  )
                  .when(is_on),
                  Element::number(id("repeat_every"), "", repeated(1), 0, PREVIEW_MOST)
                     .with_tip("ui::Repeat::every: frames between repeats after that")
                     .when(is_on),
                  Element::line(id("script"), "Keys", self.script())
                     .with_tip(
                        "Keys, one word per press: up, down, left, right, a, b, start, select, l, r; KEY*n holds it \
                         n frames; wait n waits; KEY+KEY together",
                     )
                     .when(is_on)
                     .growing(),
               ],
            ),
            row("press_row", presses),
            self.bar.form(BAR),
            Element::text("cursor_text", self.cursor_text()),
            Element::text("summary", &self.summary),
            picture("preview"),
         ],
      )
   }
}

impl Panel for MenuStylesPanel {
   fn id(&self) -> &'static str {
      "menu_styles"
   }

   fn title(&self) -> &'static str {
      "Menu styles"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let session = Rc::clone(&self.desk.session);
      let data = session.document.data();
      let is_chosen = |style: &&Json| style.text("key") == self.key.as_deref();
      let style = boxes::styles(&data)
         .find(is_chosen)
         .or_else(|| boxes::styles(&data).find(|style| menus::has_menu(style)))
         .or_else(|| boxes::styles(&data).next());
      self.key = style.and_then(|style| style.text("key")).map(str::to_string);
      self.style = style.cloned();
      drop(data);
      self.summary.clear();

      if let Err(problem) = self.try_menu() {
         self.run = None;
         self.summary = problem.message().to_string();
      }

      self.draw();
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "menus_page",
         vec![
            self.list_pane().wide(LIST_WIDTH),
            self.menu_pane().growing(),
            self.try_pane().wide(PREVIEW_WIDTH),
         ],
      )
   }

   fn hover_elements(&self) -> Vec<Element> {
      let mut moving = self.bar.moving(BAR);
      moving.push(Element::text("cursor_text", self.cursor_text()));
      moving
   }

   fn input(&mut self, id: &str, input: Input) {
      // Playing always starts with the menu opening.
      if id == "bar.play" && !self.bar.is_playing() {
         self.bar.set_frame(0);
      }

      if self.bar.input(BAR, id, &input) {
         return;
      }

      if let Some(name) = id.strip_prefix(FIELD) {
         self.change_field(name, &input);
      } else if let Some(name) = id.strip_prefix(CANCEL_KEY) {
         self.change_cancel(name, input.flag());
      } else if let Some(name) = id.strip_prefix(PREVIEW) {
         self.change_preview(name, &input);
      } else if let Some(word) = id.strip_prefix(PRESS) {
         self.press_key(word);
      } else {
         match id {
            "styles" => {
               self.key = input.text().map(str::to_string);
               self.run = None;
            }
            "give" | "take" => self.set_menu(id == "give"),
            "clear" => self.set_preview("script", "".into()),
            _ => {}
         }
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
