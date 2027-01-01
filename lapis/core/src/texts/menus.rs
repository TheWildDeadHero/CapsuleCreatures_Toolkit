//! The menu of a text box style: where its options and its cursor are, its keys, sounds and arrows, and what the
//! editors show it with.

use super::boxes::find_mut;
use super::drawing::advance;
use super::headers::{self, MENU_HEADER};
use super::menu_run::parse_script;
use crate::compilers::assets::text_box::{ARROW_SPRITE, CANCEL_KEYS, MENU_KEYS, MENU_SETTINGS, MENU_WORDS};
use crate::compilers::font_compiler::CompiledFont;
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// A style's key for its menu.
const MENU_KEY: &str = "menu";

/// The editors' key for what they show a menu with.
const PREVIEW_KEY: &str = "menu_preview";

/// The settings of a menu in the engine's order.
const SETTINGS: [&str; 23] = [
   "option_x",
   "cursor_x",
   "top",
   "row_height",
   "cursor_width",
   "cursor_height",
   "cursor",
   "wrap",
   "wrap_above",
   "input_delay",
   "move_keys",
   "move_sound",
   "order",
   CANCEL_KEYS,
   "sound_move",
   "sound_choose",
   "sound_cancel",
   "sound_open",
   ARROW_SPRITE,
   "arrow_up",
   "arrow_down",
   "arrow_amplitude",
   "arrow_speed",
];

/// The kinds of menus a preview shows.
pub const KINDS: [&str; 4] = ["column", "grid", "list", "yes_no"];

/// The options of a new preview.
const NEW_ITEMS: [&str; 7] = ["First", "Second", "Third", "Fourth", "Fifth", "Sixth", "Seventh"];

/// The options of a menu that asks yes or no.
pub const YES_NO_ITEMS: [&str; 2] = ["Yes", "No"];

/// Frames until a held key repeats, and between two repeats.
const DEFAULT_REPEAT: [i64; 2] = [40, 5];

/// Beginning of a key that names a sprite.
const SPRITE_PREFIX: &str = "sprite:";

/// What a menu's setting holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuFieldKind {
   /// A number.
   Number,
   /// One of some words.
   Word,
   /// Some of the pad's keys.
   Keys,
   /// A sprite's key.
   Sprite,
}

impl MenuFieldKind {
   /// The name users read.
   pub fn name(self) -> &'static str {
      match self {
         Self::Number => "number",
         Self::Word => "word",
         Self::Keys => "keys",
         Self::Sprite => "sprite",
      }
   }
}

/// A setting of a menu.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuField {
   /// Its key.
   pub name: &'static str,
   /// What it holds.
   pub kind: MenuFieldKind,
   /// Its lowest value.
   pub low: i64,
   /// Its highest value.
   pub high: i64,
   /// The words or keys it takes.
   pub words: &'static [&'static str],
   /// What it is when a style leaves it out.
   pub default: Json,
   /// What the engine says about it.
   pub description: String,
}

/// The keys written in a default ("key_bit(KEY_B)").
fn written_keys(text: &str) -> Vec<String> {
   text
      .split("KEY_")
      .skip(1)
      .map(|rest| {
         rest
            .chars()
            .take_while(|&c| c.is_alphanumeric() || c == '_')
            .collect()
      })
      .collect()
}

/// The settings of a menu.
pub fn fields() -> Vec<MenuField> {
   let members = headers::members(&headers::text(MENU_HEADER), "MenuStyle");
   let constants = headers::constants(&[MENU_HEADER]);
   let read = |name: &'static str| {
      let member = members.iter().find(|member| member.name == name);
      let written = member.map_or("", |member| member.default.as_str());
      let number = constants
         .get(written)
         .copied()
         .or_else(|| headers::number(written));
      let words = MENU_WORDS
         .iter()
         .find(|(own, _)| *own == name)
         .map_or(&[][..], |(_, words)| *words);
      let range = MENU_SETTINGS.iter().find(|(own, ..)| *own == name);
      let (kind, low, high, words, default) = if let Some(&(_, low, high)) = range {
         let default = match number {
            None if name == "cursor" => Json::Null,
            number => number.unwrap_or(0).into(),
         };
         (MenuFieldKind::Number, low, high, words, default)
      } else if name == CANCEL_KEYS {
         let default = Json::array(written_keys(written));
         (MenuFieldKind::Keys, 0, 0, &MENU_KEYS[..], default)
      } else if name == ARROW_SPRITE {
         (MenuFieldKind::Sprite, 0, 0, words, Json::Null)
      } else {
         let place = number
            .and_then(|number| usize::try_from(number).ok())
            .unwrap_or(0);
         let default = words.get(place).copied().unwrap_or(words[0]).into();
         (MenuFieldKind::Word, 0, words.len() as i64 - 1, words, default)
      };
      MenuField {
         name,
         kind,
         low,
         high,
         words,
         default,
         description: member.map_or(String::new(), |member| member.description.clone()),
      }
   };
   SETTINGS.into_iter().map(read).collect()
}

/// A setting by its name.
pub fn field(name: &str) -> Option<MenuField> {
   fields().into_iter().find(|field| field.name == name)
}

/// A style's menu.
fn menu_of(style: &Json) -> Option<&Json> {
   style.get(MENU_KEY).filter(|menu| menu.as_object().is_some())
}

/// Whether a style has a menu.
pub fn has_menu(style: &Json) -> bool {
   menu_of(style).is_some()
}

/// Whether a style's menu gives a setting itself.
pub fn is_given(style: &Json, name: &str) -> bool {
   menu_of(style).is_some_and(|menu| menu.has(name))
}

fn value_of(style: &Json, field: &MenuField) -> Json {
   menu_of(style)
      .and_then(|menu| menu.get(field.name))
      .unwrap_or(&field.default)
      .clone()
}

/// A style's value of a menu setting, or its default.
pub fn value(style: &Json, name: &str) -> Json {
   field(name).map_or(Json::Null, |field| value_of(style, &field))
}

/// A menu's settings as the engine's numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuNumbers {
   /// Left of an option's text.
   pub option_x: i64,
   /// Left of the cursor.
   pub cursor_x: i64,
   /// Top of the first row.
   pub top: i64,
   /// Pixels per row.
   pub row_height: i64,
   /// Width a cursor's move clears.
   pub cursor_width: i64,
   /// Height a cursor's move clears.
   pub cursor_height: i64,
   /// The cursor's glyph.
   pub cursor: Option<u8>,
   /// When the cursor goes round: see [`WRAP_ALWAYS`] and [`WRAP_ABOVE`].
   pub wrap: usize,
   /// Options from which [`WRAP_ABOVE`] counts.
   pub wrap_above: i64,
   /// Frames before keys count.
   pub input_delay: i64,
   /// Whether held keys move the cursor again.
   pub moves_repeat: bool,
   /// Whether a move that changes nothing sounds too.
   pub always_sounds: bool,
   /// Whether several keys act in one frame.
   pub takes_every_key: bool,
   /// The bits of the keys that cancel.
   pub cancel_keys: u32,
   /// The sounds: of a move, a choice, a cancel and a list that opens.
   pub sounds: [i64; 4],
   /// Whether a list has arrows.
   pub has_arrows: bool,
   /// How far the arrows bounce.
   pub arrow_amplitude: i64,
   /// How fast the arrows bounce.
   pub arrow_speed: i64,
}

/// [`MenuNumbers::wrap`]: the cursor always goes round.
pub const WRAP_ALWAYS: usize = 1;

/// [`MenuNumbers::wrap`]: it goes round with more than some options.
pub const WRAP_ABOVE: usize = 2;

/// The bits of some of the pad's keys.
pub fn key_bits<'a>(keys: impl IntoIterator<Item = &'a str>) -> u32 {
   let place = |key: &str| MENU_KEYS.iter().position(|own| *own == key);
   keys
      .into_iter()
      .filter_map(place)
      .fold(0, |bits, place| bits | 1 << place)
}

/// A style's menu as the engine's numbers.
pub fn numbers(style: &Json) -> MenuNumbers {
   let fields = fields();
   let given = |name: &str| {
      let field = fields.iter().find(|field| field.name == name);
      field.map_or(Json::Null, |field| value_of(style, field))
   };
   let number = |name: &str| given(name).as_integer().unwrap_or(0);
   let word = |name: &str| {
      let words = fields
         .iter()
         .find(|field| field.name == name)
         .map_or(&[][..], |field| field.words);
      let word = given(name);
      words
         .iter()
         .position(|own| Some(*own) == word.as_text())
         .unwrap_or(0)
   };
   MenuNumbers {
      option_x: number("option_x"),
      cursor_x: number("cursor_x"),
      top: number("top"),
      row_height: number("row_height"),
      cursor_width: number("cursor_width"),
      cursor_height: number("cursor_height"),
      cursor: given("cursor")
         .as_integer()
         .and_then(|code| u8::try_from(code).ok())
         .filter(|&code| code != u8::MAX),
      wrap: word("wrap"),
      wrap_above: number("wrap_above"),
      input_delay: number("input_delay"),
      moves_repeat: word("move_keys") > 0,
      always_sounds: word("move_sound") > 0,
      takes_every_key: word("order") > 0,
      cancel_keys: key_bits(
         given(CANCEL_KEYS)
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_text),
      ),
      sounds: ["sound_move", "sound_choose", "sound_cancel", "sound_open"].map(number),
      has_arrows: given(ARROW_SPRITE).is_true(),
      arrow_amplitude: number("arrow_amplitude"),
      arrow_speed: number("arrow_speed"),
   }
}

/// Gives a style a menu, or takes it away.
pub fn set_menu(data: &mut Json, key: &str, on: bool) -> Outcome<()> {
   let style = find_mut(data, key)?;

   if !on {
      style.remove(MENU_KEY);
   } else if !style.has(MENU_KEY) {
      style.set(MENU_KEY, Json::object([]));
   }

   Ok(())
}

/// Changes a setting of a style's menu; nothing leaves it out.
pub fn set_value(data: &mut Json, key: &str, name: &str, value: Option<Json>) -> Outcome<()> {
   let Some(field) = field(name) else {
      refuse!("the engine's menu style has no setting {}", repr_text(name));
   };
   let menu = find_mut(data, key)?.object_or_new(MENU_KEY);
   let Some(mut value) = value else {
      menu.remove(name);
      return Ok(());
   };

   match field.kind {
      MenuFieldKind::Number => {
         let fits = value
            .as_integer()
            .is_some_and(|value| (field.low..=field.high).contains(&value));

         if !fits {
            refuse!("menu {name} is {}-{}", field.low, field.high);
         }
      }
      MenuFieldKind::Word => {
         if !value.as_text().is_some_and(|word| field.words.contains(&word)) {
            refuse!("menu {name} is one of {}", field.words.join(", "));
         }
      }
      MenuFieldKind::Keys => {
         let keys: Option<Vec<&str>> = value
            .as_array()
            .and_then(|keys| keys.iter().map(Json::as_text).collect());
         let Some(keys) = keys.filter(|keys| keys.iter().all(|key| field.words.contains(key))) else {
            refuse!("menu {name} lists keys of {}", field.words.join(", "));
         };
         value = Json::array(field.words.iter().copied().filter(|key| keys.contains(key)));
      }
      MenuFieldKind::Sprite => {
         if !value.as_text().is_some_and(|key| key.starts_with(SPRITE_PREFIX)) {
            refuse!("menu {name} names a sprite asset (sprite:NAME)");
         }
      }
   }

   menu.set(name, value);
   Ok(())
}

/// What the editors show a style's menu with, complete.
pub fn preview_data(style: &Json) -> Json {
   let mut preview = Json::object([
      ("kind", KINDS[0].into()),
      ("columns", 2.into()),
      ("shown", 4.into()),
      ("cursor", 0.into()),
      ("cancel", true.into()),
      ("script", "down down a".into()),
      ("items", Json::array(NEW_ITEMS)),
      ("repeat", Json::array(DEFAULT_REPEAT)),
   ]);
   let own = style
      .get("editor")
      .and_then(|editor| editor.get(PREVIEW_KEY))
      .and_then(Json::as_object);

   for (key, value) in own.into_iter().flatten() {
      preview.set(key, value.clone());
   }

   preview
}

/// The settings of a menu's preview with what each holds.
const PREVIEW_SETTINGS: [(&str, &str); 12] = [
   ("kind", "one of KINDS"),
   ("items", "a list of option texts (text:KEY: a table's text)"),
   ("columns", "grid columns (2 or more)"),
   ("option_width", "grid pixels per column (0: fitted)"),
   ("shown", "list rows shown"),
   ("cursor", "the first option under the cursor"),
   ("cancel", "a cancel key answers (true / false)"),
   ("script", "the keys (parse_script())"),
   ("repeat", "[start, every] frames of the pad's repeat"),
   ("fit", "the window fitted to the options"),
   ("x", "the window's column (cells)"),
   ("y", "its row"),
];

/// Changes what the editors show a menu with; nothing sets the default.
pub fn set_preview(data: &mut Json, key: &str, name: &str, value: Option<Json>) -> Outcome<()> {
   let Some((_, rule)) = PREVIEW_SETTINGS.iter().find(|(own, _)| *own == name) else {
      let known = PREVIEW_SETTINGS.map(|(own, _)| own).join(", ");
      refuse!("a menu preview has no setting {} ({known})", repr_text(name));
   };
   let is_count = |value: &Json| value.as_integer().is_some_and(|value| value >= 0);
   let fits = value.as_ref().is_none_or(|value| match name {
      "kind" => value.as_text().is_some_and(|kind| KINDS.contains(&kind)),
      "items" => value
         .as_array()
         .is_some_and(|items| items.iter().all(|item| item.as_text().is_some())),
      "cancel" | "fit" => value.as_bool().is_some(),
      "script" => value.as_text().is_some(),
      "repeat" => value
         .as_array()
         .is_some_and(|frames| frames.len() == DEFAULT_REPEAT.len() && frames.iter().all(is_count)),
      _ => is_count(value),
   });

   if !fits {
      refuse!("menu preview {name} is {rule}");
   }

   if let Some(script) = value
      .as_ref()
      .filter(|_| name == "script")
      .and_then(Json::as_text)
   {
      parse_script(script)?;
   }

   let preview = find_mut(data, key)?
      .object_or_new("editor")
      .object_or_new(PREVIEW_KEY);

   match value {
      Some(value) => preview.set(name, value),
      None => {
         preview.remove(name);
      }
   }

   Ok(())
}

/// Warnings about a style's menu.
pub fn check(style: &Json, font: Option<&CompiledFont>) -> Vec<String> {
   if !has_menu(style) {
      return Vec::new();
   }

   let menu = numbers(style);
   let Some(cursor) = menu.cursor else {
      return Vec::new();
   };
   let mut found = Vec::new();

   if font.is_some_and(|font| advance(font, cursor) == 0) {
      found.push(format!(
         "warning: the menu's cursor glyph {cursor} is not in the window's font (nothing is drawn)"
      ));
   }

   if menu.cursor_width != 0 && menu.cursor_x + menu.cursor_width > menu.option_x {
      found.push(format!(
         "warning: a cursor move clears {} pixels from {}, into the options at {}",
         menu.cursor_width, menu.cursor_x, menu.option_x
      ));
   }

   found
}

/// A style's menu as lines of text.
pub fn lines(style: &Json) -> Vec<String> {
   let key = plain(style.get("key").unwrap_or(&Json::Null));

   if !has_menu(style) {
      return vec![format!("{key}: no menu")];
   }

   let setting = |field: MenuField| {
      let note = if is_given(style, field.name) {
         ""
      } else {
         " (default)"
      };
      format!("  {} = {}{note}", field.name, plain(&value_of(style, &field)))
   };
   let head = std::iter::once(format!("{key}: menu"));
   head.chain(fields().into_iter().map(setting)).collect()
}
