//! Presenters: who stands on the battle's stage, how they come and go and what they say.

use std::path::{Path, PathBuf};

use super::common::{
   I8_MAX, I8_MIN, Texts, U8_MAX, check_keys, codes, integer, integer_or, joined, name_of, part, position,
   reference_key,
};
use super::manifest::{file_name, system_reason};
use crate::compilers::manifest_paths::resolved;
use crate::compilers::sequence::{Op, Sequence, SequenceLimits, compile_sequence};
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json};
use crate::refuse;

/// The most presenters of a party.
pub const MAX_PRESENTERS: usize = 2;

/// How presenters move, by number. Only an exit can be the last one.
pub const MOTIONS: [&str; 5] = ["none", "slide", "fade", "sequence", "stay"];

/// Where slides come from, by number.
pub const EDGES: [&str; 5] = ["side", "left", "right", "top", "bottom"];

/// When presenters leave, by number.
pub const EXIT_MOMENTS: [&str; 2] = ["send_out", "after_intro"];

/// Frames of a motion that gives none.
pub const DEFAULT_MOTION_FRAMES: i64 = 24;

/// What presenters say.
pub const PRESENTER_TEXTS: [&str; 3] = ["intro", "defeat", "victory"];

/// The placeholders of those texts.
const TEXT_PLACEHOLDERS: [&str; 1] = ["party"];

/// The keys of a presenter besides its texts.
const PRESENTER_KEYS: [&str; 6] = ["name", "sprite", "at", "enter", "exit", "returns"];

/// The keys of an entrance.
const ENTER_KEYS: [&str; 4] = ["style", "frames", "from", "sequence"];

/// The keys of an exit.
const EXIT_KEYS: [&str; 5] = ["style", "frames", "from", "when", "sequence"];

/// The motions without movement.
pub const STILL_MOTIONS: [&str; 2] = ["none", "stay"];

/// The motion that plays a sequence.
const SEQUENCE_MOTION: &str = "sequence";

/// The motion of presenters who do not leave.
const STAY_MOTION: &str = "stay";

/// The flag of presenters who leave after the introduction.
const EXITS_AFTER_INTRO: i64 = 1;

/// The flag of presenters who stay.
const STAYS: i64 = 2;

/// The flag of presenters who come back at the end.
const RETURNS: i64 = 4;

/// The sprites a presenter's sequence can use.
const SEQUENCE_SLOTS: [i64; 2] = [14, 15];

/// The commands a presenter's sequence can use.
const SEQUENCE_OPS: [Op; 20] = [
   Op::Blend,
   Op::BlendRamp,
   Op::End,
   Op::Goto,
   Op::Jump,
   Op::Next,
   Op::Repeat,
   Op::Sfx,
   Op::Song,
   Op::SongFade,
   Op::SprAffine,
   Op::SprAnim,
   Op::SprBlend,
   Op::SprLoad,
   Op::SprMove,
   Op::SprObjWindow,
   Op::SprPos,
   Op::SprShow,
   Op::Wait,
   Op::WaitFor,
];

/// How the names of commands about sprites begin.
const SPRITE_PREFIX: &str = "spr_";

/// The flag of a stage that resets the visuals.
const RESETS_VISUALS: i64 = 1;

/// Compiles the presenters.
pub struct PresenterCompiler<'a> {
   /// The folder the paths of sequences start from.
   pub folder: &'a Path,
   /// Encodes what presenters say.
   pub texts: &'a Texts,
   /// The files read so far.
   pub files: &'a mut Vec<PathBuf>,
}

impl PresenterCompiler<'_> {
   /// Compiles every presenter.
   pub fn compile(&mut self, entries: &[Json], at: &str) -> Outcome<Vec<Json>> {
      let mut presenters = Vec::new();

      for (index, entry) in entries.iter().enumerate() {
         let at = format!("{at}: presenters[{index}] ({})", name_of(entry));
         presenters.push(self.presenter(entry, &at)?);
      }

      Ok(presenters)
   }

   fn presenter(&mut self, entry: &Json, at: &str) -> Outcome<Json> {
      check_keys(entry, &[&PRESENTER_KEYS[..], &PRESENTER_TEXTS].concat(), at)?;
      let sprite = part(entry, "sprite");
      let is_sprite = sprite.as_text().is_some_and(|key| key.starts_with("sprite:"));

      if !sprite.is_null() && !is_sprite {
         refuse!("{at}.sprite: a sprite asset key (\"sprite:NAME\")");
      }

      let middle = Json::array([0, 0]);
      let place = entry.get("at").unwrap_or(&middle);
      let Some([across, down]) = place.as_array().map(Vec::as_slice) else {
         refuse!("{at}.at: [dx, dy]");
      };
      let offset = |value: &Json| integer(value, I8_MIN, I8_MAX, &format!("{at}.at"));
      let (across, down) = (offset(across)?, offset(down)?);
      let enter = self.motion(part(entry, "enter"), false, &format!("{at}.enter"))?;
      let exit = self.motion(part(entry, "exit"), true, &format!("{at}.exit"))?;
      let returns = match entry.get("returns") {
         None => false,
         Some(Json::Bool(returns)) => *returns,
         Some(_) => refuse!("{at}.returns: true or false"),
      };
      let flag = |is_set: bool, flag: i64| if is_set { flag } else { 0 };
      let exits_after_intro = exit.integer("when") == Some(1);
      let stays = exit.integer("style").map(|style| MOTIONS[style as usize]) == Some(STAY_MOTION);
      let flags = flag(exits_after_intro, EXITS_AFTER_INTRO) | flag(stays, STAYS) | flag(returns, RETURNS);
      let mut texts = Json::object([]);

      for key in PRESENTER_TEXTS {
         let text = entry.get(key).map(|text| {
            let encoded = self
               .texts
               .encode_with_terms(text, &format!("{at}.{key}"), &TEXT_PLACEHOLDERS);
            encoded.map(|text| codes(&text))
         });
         texts.set(key, text.transpose()?.unwrap_or_default());
      }

      let key = match sprite.as_text() {
         Some(_) => reference_key(sprite, &format!("{at}.sprite"))?,
         None => 0,
      };
      Ok(Json::object([
         ("name", part(entry, "name").clone()),
         ("sprite", key.into()),
         ("dx", across.into()),
         ("dy", down.into()),
         ("enter", enter),
         ("exit", exit),
         ("flags", flags.into()),
         ("texts", texts),
      ]))
   }

   /// How a presenter comes or goes. The sequence of one is a record of [`Sequence::to_json`].
   fn motion(&mut self, source: &Json, is_exit: bool, at: &str) -> Outcome<Json> {
      let nothing = Json::object([]);
      let source = if source.is_null() { &nothing } else { source };
      check_keys(source, if is_exit { &EXIT_KEYS[..] } else { &ENTER_KEYS }, at)?;
      let styles = if is_exit {
         &MOTIONS[..]
      } else {
         &MOTIONS[..MOTIONS.len() - 1]
      };
      let word = |key: &str, words: &[&str]| match source.get(key) {
         None => Ok(0),
         given => position(words, given).ok_or_else(|| {
            let words = joined(words, "");
            StudioError::new(format!("{at}.{key}: one of {words}"))
         }),
      };
      let style = word("style", styles)?;
      let range = match STILL_MOTIONS.contains(&MOTIONS[style]) {
         true => (0, 0),
         false => (1, U8_MAX),
      };
      let frames = integer_or(
         source,
         "frames",
         DEFAULT_MOTION_FRAMES.min(range.1),
         range,
         &format!("{at}.frames"),
      )?;
      let edge = word("from", &EDGES)?;
      let when = word("when", &EXIT_MOMENTS)?;
      let has_sequence = MOTIONS[style] == SEQUENCE_MOTION;

      if has_sequence != source.has("sequence") {
         refuse!("{at}: the sequence style needs a sequence (and only it takes one)");
      }

      let sequence = match has_sequence {
         true => self.sequence(part(source, "sequence"), at)?.to_json(),
         false => Json::Null,
      };
      Ok(Json::object([
         ("style", style.into()),
         ("frames", frames.into()),
         ("from", edge.into()),
         ("when", when.into()),
         ("seq", sequence),
      ]))
   }

   /// Compiles a presenter's sequence, which can use little of what sequences can.
   fn sequence(&mut self, name: &Json, at: &str) -> Outcome<Sequence> {
      let Some(name) = name.as_text().filter(|name| !name.is_empty()) else {
         refuse!("{at}.sequence: a path");
      };
      let path = resolved(&self.folder.join(name));
      let file = file_name(&path);
      self.files.push(path.clone());
      let text = std::fs::read_to_string(&path).map_err(|problem| {
         let (path, reason) = (path.display(), system_reason(&problem));
         StudioError::new(format!("{at}: cannot read {path}: {reason}"))
      })?;
      let manifest = json::parse(&text)
         .map_err(|problem| StudioError::new(format!("{at}: {file}: invalid JSON ({problem})")))?;
      let sequence = compile_sequence(&manifest, SequenceLimits::default(), &self.texts.page)
         .map_err(|problem| StudioError::new(format!("{at}: {file} does not compile: {problem}")))?;

      for command in &sequence.commands {
         let op = command.op;

         if !SEQUENCE_OPS.contains(&op) {
            let allowed = joined(SEQUENCE_OPS.map(Op::name), "");
            refuse!("{at}: {file}: {op} is not allowed in a presenter sequence (allowed: {allowed})");
         }

         if op.name().starts_with(SPRITE_PREFIX) && !SEQUENCE_SLOTS.contains(&command.a) {
            let [first, last] = SEQUENCE_SLOTS;
            refuse!(
               "{at}: {file}: sprite slot {}: presenter sequences use slots {first} and {last}",
               command.a
            );
         }
      }

      if sequence
         .stages
         .iter()
         .any(|stage| stage.flags & RESETS_VISUALS != 0)
      {
         refuse!("{at}: {file}: a presenter sequence may not reset the visuals");
      }

      Ok(sequence)
   }
}
