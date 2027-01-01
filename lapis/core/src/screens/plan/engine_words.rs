//! What the engine's headers call the parts of a screen, and the plans' words for them.

use std::rc::Rc;

use super::fades::FadeStyle;
use crate::compilers::assets::sprite::OBJECT_SIZES;
use crate::engine;
use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;
use crate::texts::headers;

/// The header of a screen's steps, transitions and calls.
pub const SCREEN_HEADER: &str = "include/capsule/screen/screen.h";

/// The header of a screen's sprites.
const SPRITES_HEADER: &str = "include/capsule/screen/sprites.h";

/// The header of fades.
const FADE_HEADER: &str = "include/capsule/screen/fade.h";

/// The header of palettes.
const PALETTE_HEADER: &str = "include/capsule/gfx/palette.h";

/// What the names of sprite shapes begin with.
const SHAPE_PREFIX: &str = "OBJ_";

/// What the names of affine modes begin with.
const AFFINE_PREFIX: &str = "kAffine";

/// What the name of an enum's last entry begins with when it is only a count.
const COUNT_PREFIX: &str = "NUM_";

/// The engine's names of the transitions it has ready.
const PRESET_NAMES: [(&str, &str); 3] = [
   ("none", "kNoTransition"),
   ("to_black", "kFadeToBlack"),
   ("from_black", "kFadeFromBlack"),
];

/// Most sprites of a screen when the engine does not say.
const DEFAULT_MAX_SPRITES: i64 = 64;

/// Most steps of a frame when the engine does not say.
const DEFAULT_MAX_STEPS: i64 = 8;

/// A list of names of the engine that plans have words for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineList {
   /// The steps of a frame.
   Steps,
   /// Sprite shapes.
   Shapes,
   /// Sprite drawing modes.
   Modes,
   /// Sprite affine modes.
   Affine,
   /// How a fade rounds.
   Roundings,
   /// The transitions the engine has ready.
   Presets,
}

/// The words of a list, each with the engine's name.
#[derive(Clone, Debug, Default)]
pub struct Words(Vec<(String, String)>);

impl Words {
   /// The words.
   pub fn words(&self) -> impl Iterator<Item = &str> {
      self.0.iter().map(|(word, _)| word.as_str())
   }

   /// The words with commas between them.
   pub fn joined(&self, separator: &str) -> String {
      self.words().collect::<Vec<_>>().join(separator)
   }

   /// The engine's name for a word.
   pub fn engine_name(&self, word: &str) -> Option<&str> {
      let found = self.0.iter().find(|(known, _)| known == word);
      found.map(|(_, name)| name.as_str())
   }

   /// Whether a word is one of them.
   pub fn has(&self, word: &str) -> bool {
      self.engine_name(word).is_some()
   }
}

impl EngineList {
   /// The list's words.
   pub fn words(self) -> Outcome<Words> {
      let video = headers::VIDEO_HEADER;
      let named = |names: Vec<String>, prefix: &str| {
         let word = |name: String| {
            let word = snake_case(name.strip_prefix(prefix).unwrap_or(&name));
            (word, name)
         };
         Words(names.into_iter().map(word).collect())
      };
      Ok(match self {
         Self::Steps => named(enumerators(SCREEN_HEADER, "Step")?, ""),
         Self::Shapes => named(enumerators(video, "ObjShape")?, SHAPE_PREFIX),
         Self::Modes => named(enumerators(video, "ObjMode")?, ""),
         Self::Roundings => named(enumerators(PALETTE_HEADER, "Rounding")?, ""),
         Self::Affine => {
            let header = headers::text(SPRITES_HEADER);
            let names = headers::constant_names(&header);
            let names =
               names.filter(|name| name.starts_with(AFFINE_PREFIX) && name.len() > AFFINE_PREFIX.len());
            named(names.map(str::to_string).collect(), AFFINE_PREFIX)
         }
         Self::Presets => {
            let header = headers::text(SCREEN_HEADER);
            let has = |name: &str| headers::word_places(&header, name).next().is_some();
            let known = PRESET_NAMES.into_iter().filter(|(_, name)| has(name));
            Words(known.map(|(word, name)| (word.into(), name.into())).collect())
         }
      })
   }
}

/// A name of the engine as a plan writes it: "BuildOam" is "build_oam".
pub fn snake_case(name: &str) -> String {
   let mut word = String::new();
   let mut was_small = false;

   for letter in name.chars() {
      if was_small && letter.is_ascii_uppercase() {
         word.push('_');
      }

      was_small = letter.is_ascii_lowercase() || letter.is_ascii_digit();
      word.extend(letter.to_lowercase());
   }

   word
}

/// A plan's name as the engine writes names: "build_oam" is "BuildOam".
pub fn camel_case(name: &str) -> String {
   let mut camel = String::new();

   for part in name.split('_') {
      let mut letters = part.chars();
      camel.extend(letters.next().into_iter().flat_map(char::to_uppercase));
      camel.push_str(letters.as_str());
   }

   camel
}

/// The entries of an enum of a header, in their order.
fn enumerators(header: &str, name: &str) -> Outcome<Vec<String>> {
   let text = headers::text(header);
   let body = headers::word_places(&text, name).find_map(|at| {
      let before = text[..at].trim_end();
      let before = ["class", "struct"]
         .iter()
         .find_map(|word| before.strip_suffix(word))
         .unwrap_or(before);

      if !before.trim_end().ends_with("enum") {
         return None;
      }

      let after = &text[at + name.len()..];
      let start = after.find(['{', ';'])?;
      let body = after[start..].strip_prefix('{')?;
      Some(&body[..body.find("};")?])
   });
   let Some(body) = body else {
      refuse!("the engine has no enum {name} (an older engine?)");
   };
   let code: String = body
      .lines()
      .map(|line| line.split("//").next().unwrap_or_default())
      .collect::<Vec<_>>()
      .join("\n");
   Ok(code
      .split(',')
      .map(|part| part.split('=').next().unwrap_or_default().trim().to_string())
      .filter(|name| !name.is_empty() && !name.starts_with(COUNT_PREFIX))
      .collect())
}

/// What stands between the braces after "NAME = {" or "NAME[] = {" in a header.
fn braces_of(header: &str, name: &str) -> Option<Rc<str>> {
   let text = headers::text(header);
   headers::word_places(&text, name).find_map(|at| {
      let rest = text[at + name.len()..].trim_start();
      let rest = rest.strip_prefix("[]").unwrap_or(rest).trim_start();
      let body = rest.strip_prefix('=')?.trim_start().strip_prefix('{')?;
      Some(body[..body.find('}')?].into())
   })
}

fn last_name(path: &str) -> &str {
   path.rsplit("::").next().unwrap_or(path)
}

/// The steps of a frame when a plan names none.
pub fn default_steps() -> Outcome<Vec<String>> {
   let Some(body) = braces_of(SCREEN_HEADER, "kDefaultSteps") else {
      refuse!("the engine has no screen::kDefaultSteps");
   };
   Ok(body
      .split(',')
      .map(str::trim)
      .filter(|name| !name.is_empty())
      .map(|name| snake_case(last_name(name)))
      .collect())
}

/// The engine's own fade style.
pub fn handheld_fade() -> Outcome<FadeStyle> {
   let body = braces_of(FADE_HEADER, "kHandheldFade");
   let parts: Vec<&str> = body
      .as_deref()
      .unwrap_or_default()
      .split(',')
      .map(str::trim)
      .collect();
   let [step, finish_calls, alternate, rounding] = parts[..] else {
      refuse!("the engine has no screen::fade::kHandheldFade");
   };
   Ok(FadeStyle {
      step: headers::number(step).unwrap_or(0),
      finish_calls: headers::number(finish_calls).unwrap_or(0),
      alternate: alternate == "true",
      rounding: snake_case(last_name(rounding)),
   })
}

/// Whether the engine's screens have a call.
pub fn has_call(call: &str) -> bool {
   let header = headers::text(SCREEN_HEADER);
   headers::word_places(&header, call).any(|at| {
      let is_call = header[at + call.len()..].trim_start().starts_with('(');
      let before = header[..at].trim_end();
      is_call && before.len() < at && before.ends_with("void")
   })
}

/// Width and height of a sprite's shape in a size, pixels.
pub fn object_size(shape: &str, size: i64) -> Outcome<(i64, i64)> {
   let shapes = EngineList::Shapes.words()?;
   let names = ["OBJ_SQUARE", "OBJ_WIDE", "OBJ_TALL"];
   let wanted = shapes.engine_name(shape);
   let Some(shape_number) = names.iter().position(|&name| Some(name) == wanted) else {
      refuse!("{}", repr_text(shape));
   };
   let found = OBJECT_SIZES
      .into_iter()
      .find(|&(_, _, shape, number)| usize::from(shape) == shape_number && i64::from(number) == size);

   match found {
      Some((w, h, ..)) => Ok((w as i64, h as i64)),
      None => refuse!("no OBJ size {size} of shape {shape}"),
   }
}

/// Most sprites of a screen.
pub fn max_sprites() -> i64 {
   engine::header_constant("capsule/screen/sprites.h", "kMaxSprites", DEFAULT_MAX_SPRITES)
}

/// Most steps of a frame.
pub fn max_steps() -> i64 {
   engine::header_constant("capsule/screen/screen.h", "kMaxSteps", DEFAULT_MAX_STEPS)
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn names_change_between_the_engine_and_plans() {
      assert_eq!(snake_case("BuildOam2X"), "build_oam2_x");
      assert_eq!(snake_case("OBJ_SQUARE"), "obj_square");
      assert_eq!(camel_case("build__oam"), "BuildOam");
   }
}
