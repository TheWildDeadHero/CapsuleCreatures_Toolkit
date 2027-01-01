//! How a screen opens, comes in, goes out and leaves.

use super::engine_words::{EngineList, handheld_fade, has_call};
use super::is_name;
use crate::compilers::colors::Color5;
use crate::compilers::manifests::loose_integer;
use crate::error::Outcome;
use crate::json::{Json, plain, repr, repr_text};
use crate::refuse;
use crate::screens::graphics::color_of;

/// The amount of a fade that shows a screen as it is.
pub const CLEAR: i64 = 0;

/// The amount of a fade that shows only its color.
pub const FULL: i64 = 16;

/// The moments that have a transition: this screen opens over another, comes in, and goes out.
pub const TRANSITIONS: [&str; 3] = ["open", "in", "out"];

/// Where a fade starts and ends, and its color.
pub type Preset = (i64, i64, &'static str);

/// The words for whole transitions: where a fade starts and ends, and its color.
pub const PRESETS: [(&str, Option<Preset>); 5] = [
   ("none", None),
   ("to_black", Some((CLEAR, FULL, "#000000"))),
   ("from_black", Some((FULL, CLEAR, "#000000"))),
   ("to_white", Some((CLEAR, FULL, "#f8f8f8"))),
   ("from_white", Some((FULL, CLEAR, "#f8f8f8"))),
];

/// The transitions of a new plan.
pub const NEW_TRANSITIONS: [(&str, &str); 3] =
   [("open", "to_black"), ("in", "from_black"), ("out", "to_black")];

/// The words for which banks fade.
const MASKS: [(&str, i64); 3] = [("all", ALL_BANKS), ("bg", 0xFFFF), ("obj", 0xFFFF_0000)];

/// Every bank fades.
const ALL_BANKS: i64 = 0xFFFF_FFFF;

/// The keys of a fade.
const FADE_KEYS: [&str; 5] = ["mask", "delay", "from", "to", "color"];

/// The keys of a fade style.
const STYLE_KEYS: [&str; 4] = ["step", "finish_calls", "alternate", "rounding"];

/// The key of a plan's fade style.
const STYLE_KEY: &str = "fade_style";

/// Fewest calls a fade waits between steps; less than none makes the steps larger.
const MIN_DELAY: i64 = -128;

/// Most calls a fade waits between steps.
const MAX_DELAY: i64 = 127;

/// The rounding that always goes down.
const FLOOR: &str = "floor";

/// Most calls looked at of a fade that never ends.
const MAX_FADE_CALLS: usize = 4096;

/// The calls that end a screen.
pub const EXIT_CALLS: [&str; 4] = ["close", "close_now", "replace", "replace_now"];

/// The keys of a plan's exit.
const EXIT_KEYS: [&str; 2] = ["call", "next"];

/// A fade from one amount to another.
#[derive(Clone, Debug, PartialEq)]
pub struct Fade {
   /// The banks that fade, a bit each: the low half the layers', the high half the sprites'.
   pub mask: i64,
   /// Calls between steps.
   pub delay: i64,
   /// The first amount.
   pub from: i64,
   /// The last amount.
   pub to: i64,
   /// The color, as the plan has it.
   pub color: Json,
}

/// Reads a transition: a word or a fade. Its color is not checked.
pub fn read_fade(value: &Json) -> Outcome<Option<Fade>> {
   if let Some(word) = value.as_text() {
      let Some((_, preset)) = PRESETS.into_iter().find(|(known, _)| *known == word) else {
         refuse!(
            "transition {}: one of {} or a fade object",
            repr_text(word),
            PRESETS.map(|(word, _)| word).join(", ")
         );
      };
      return Ok(preset.map(|(from, to, color)| Fade {
         mask: ALL_BANKS,
         delay: 0,
         from,
         to,
         color: color.into(),
      }));
   }

   let Some(object) = value.as_object() else {
      refuse!("a transition is a preset word or a fade object");
   };
   let mut unknown: Vec<&str> = object
      .keys()
      .map(String::as_str)
      .filter(|key| !FADE_KEYS.contains(key))
      .collect();

   if !unknown.is_empty() {
      unknown.sort_unstable();
      refuse!("a fade has no {}", unknown.join(", "));
   }

   let mask = match value.get("mask") {
      None => ALL_BANKS,
      Some(Json::Text(word)) => match MASKS.into_iter().find(|(known, _)| known == word) {
         Some((_, mask)) => mask,
         None => refuse!(
            "mask: one of {} or a number",
            MASKS.map(|(word, _)| word).join(", ")
         ),
      },
      Some(number) => match number.as_integer().filter(|mask| (0..=ALL_BANKS).contains(mask)) {
         Some(mask) => mask,
         None => refuse!("mask: a 32-bit bank mask (bits 0-15 BG, 16-31 OBJ)"),
      },
   };
   let delay = value.get("delay").map_or(Some(0), loose_integer);
   let Some(delay) = delay.filter(|delay| (MIN_DELAY..=MAX_DELAY).contains(delay)) else {
      refuse!("delay: {MIN_DELAY}-{MAX_DELAY}");
   };
   let amount = |key: &str, missing: i64| {
      let amount = value.get(key).map_or(Some(missing), Json::as_integer);
      match amount.filter(|amount| (CLEAR..=FULL).contains(amount)) {
         Some(amount) => Ok(amount),
         None => refuse!("{key}: {CLEAR}-{FULL}"),
      }
   };
   Ok(Some(Fade {
      mask,
      delay,
      from: amount("from", CLEAR)?,
      to: amount("to", FULL)?,
      color: value.get("color").cloned().unwrap_or_else(|| "#000000".into()),
   }))
}

/// Reads a transition and checks its color too.
pub fn fade_of(value: &Json) -> Outcome<Option<Fade>> {
   let fade = read_fade(value)?;

   if let Some(fade) = &fade {
      color_of(&fade.color)?;
   }

   Ok(fade)
}

/// A plan's transition of a moment.
pub fn transition(plan: &Json, moment: &str) -> Json {
   let own = plan.get("transitions").and_then(|all| all.get(moment));
   own.cloned().unwrap_or_else(|| {
      let new = NEW_TRANSITIONS.into_iter().find(|(known, _)| *known == moment);
      new.map_or(Json::Null, |(_, word)| word.into())
   })
}

/// The transitions of a new plan, as the plan has them.
pub fn new_transitions() -> Json {
   Json::object(NEW_TRANSITIONS.map(|(moment, word)| (moment, word.into())))
}

/// Sets a transition: a word, or a fade.
pub fn set_transition(plan: &mut Json, moment: &str, value: Json) -> Outcome<()> {
   if !TRANSITIONS.contains(&moment) {
      refuse!("transitions are {}", TRANSITIONS.join(", "));
   }

   fade_of(&value)?;

   if !plan.has("transitions") {
      plan.set("transitions", new_transitions());
   }

   plan.object_or_new("transitions").set(moment, value);
   Ok(())
}

/// How the steps of fades go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FadeStyle {
   /// The amount changes this much each step.
   pub step: i64,
   /// Calls after the last amount.
   pub finish_calls: i64,
   /// Whether layers and sprites take turns.
   pub alternate: bool,
   /// How the colors between are rounded.
   pub rounding: String,
}

impl FadeStyle {
   fn to_json(&self) -> Json {
      Json::object([
         ("step", self.step.into()),
         ("finish_calls", self.finish_calls.into()),
         ("alternate", self.alternate.into()),
         ("rounding", self.rounding.as_str().into()),
      ])
   }
}

/// The fade style of a plan: the engine's with the plan's changes.
pub fn fade_style(plan: &Json) -> Outcome<FadeStyle> {
   let mut style = handheld_fade()?;
   let own = |key: &str| plan.get(STYLE_KEY)?.get(key);

   if let Some(step) = own("step").and_then(loose_integer) {
      style.step = step;
   }

   if let Some(calls) = own("finish_calls").and_then(loose_integer) {
      style.finish_calls = calls;
   }

   if let Some(alternate) = own("alternate") {
      style.alternate = alternate.is_true();
   }

   if let Some(rounding) = own("rounding") {
      style.rounding = plain(rounding);
   }

   Ok(style)
}

/// Changes the fade style; nothing makes it the engine's again. Only what differs from the engine's is kept.
pub fn set_fade_style(plan: &mut Json, style: Option<&Json>) -> Outcome<()> {
   let Some(style) = style else {
      plan.remove(STYLE_KEY);
      return Ok(());
   };
   let engines = handheld_fade()?.to_json();
   let mut merged = engines.clone();

   for (key, value) in style.as_object().into_iter().flatten() {
      merged.set(key, value.clone());
   }

   let keys = merged
      .as_object()
      .into_iter()
      .flatten()
      .map(|(key, _)| key.as_str());

   if !keys.eq(STYLE_KEYS) {
      refuse!("a fade style has {}", STYLE_KEYS.join(", "));
   }

   for key in ["step", "finish_calls"] {
      if !merged
         .integer(key)
         .is_some_and(|number| (0..=FULL).contains(&number))
      {
         refuse!("{key}: 0-{FULL}");
      }
   }

   let roundings = EngineList::Roundings.words()?;
   let is_flag = merged.get("alternate").and_then(Json::as_bool).is_some();

   if !is_flag || !merged.text("rounding").is_some_and(|word| roundings.has(word)) {
      refuse!("alternate is true / false; rounding {}", roundings.joined(" or "));
   }

   let mut changes = Json::object([]);

   for key in STYLE_KEYS {
      if let Some(value) = merged.get(key).filter(|value| engines.get(key) != Some(value)) {
         changes.set(key, value.clone());
      }
   }

   if changes.is_true() {
      plan.set(STYLE_KEY, changes);
   } else {
      plan.remove(STYLE_KEY);
   }

   Ok(())
}

/// The amounts of layers and sprites at one call of a fade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Amounts {
   /// The layers'.
   pub background: i64,
   /// The sprites'.
   pub objects: i64,
}

/// A fade call by call.
pub fn fade_frames(fade: Option<&Fade>, style: &FadeStyle) -> Vec<Amounts> {
   let Some(fade) = fade else {
      return Vec::new();
   };
   // A negative delay makes the steps larger instead.
   let step = style.step - fade.delay.min(0);
   let delay = fade.delay.max(0);
   let mut next = fade.from;
   let mut shown = Amounts {
      background: fade.from,
      objects: fade.from,
   };
   let mut waited = delay;
   let mut is_objects_turn = false;
   let mut is_finishing = false;
   let mut finished = 0;
   let mut frames = Vec::new();

   while frames.len() < MAX_FADE_CALLS {
      if is_finishing {
         frames.push(shown);

         if finished == style.finish_calls {
            break;
         }

         finished += 1;
         continue;
      }

      if !is_objects_turn {
         if waited < delay {
            waited += 1;
            frames.push(shown);
            continue;
         }

         waited = 0;
      }

      if !style.alternate || !is_objects_turn {
         shown.background = next;
      }

      if !style.alternate || is_objects_turn {
         shown.objects = next;
      }

      is_objects_turn = style.alternate && !is_objects_turn;

      if !is_objects_turn {
         is_finishing = next == fade.to;
         next = if next < fade.to {
            (next + step).min(fade.to)
         } else {
            (next - step).max(fade.to)
         };
      }

      frames.push(shown);
   }

   frames
}

/// A fade at one of its calls.
#[derive(Clone, Debug, PartialEq)]
pub struct FadeMoment {
   /// The amounts.
   pub amounts: Amounts,
   /// The color.
   pub color: Color5,
   /// The banks that fade.
   pub mask: i64,
   /// How it rounds.
   pub rounding: String,
}

impl FadeMoment {
   /// A color of a bank as the fade shows it.
   pub fn apply(&self, color: Color5, bank: usize, is_object: bool) -> Color5 {
      let (bit, amount) = if is_object {
         (bank + crate::screens::graphics::BANKS, self.amounts.objects)
      } else {
         (bank, self.amounts.background)
      };

      if self.mask >> bit & 1 == 0 {
         return color;
      }

      let blended = |(own, target): (u8, u8)| {
         let change = (i64::from(target) - i64::from(own)) * amount;
         let step = if self.rounding == FLOOR {
            change.div_euclid(FULL)
         } else {
            change / FULL
         };
         (i64::from(own) + step) as u8
      };
      let mut channels = color.0.into_iter().zip(self.color.0).map(blended);
      Color5(std::array::from_fn(|_| channels.next().unwrap_or_default()))
   }
}

/// The fade of a transition at a call; its last one for later calls, nothing when it does not fade.
pub fn fade_at(plan: &Json, moment: &str, call: i64) -> Outcome<Option<FadeMoment>> {
   let fade = fade_of(&transition(plan, moment))?;
   let style = fade_style(plan)?;
   let frames = fade_frames(fade.as_ref(), &style);
   let (Some(fade), Some(last)) = (fade, frames.last()) else {
      return Ok(None);
   };
   let count = frames.len() as i64;
   // A negative call counts from the end.
   let at = if call < 0 { call + count } else { call };

   if at < 0 {
      refuse!("list index out of range");
   }

   Ok(Some(FadeMoment {
      amounts: *frames.get(at as usize).unwrap_or(last),
      color: color_of(&fade.color)?,
      mask: fade.mask,
      rounding: style.rounding,
   }))
}

/// How a screen leaves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exit {
   /// The engine's call.
   pub call: String,
   /// The plan that takes its place; empty without one.
   pub next: String,
}

impl Exit {
   /// Whether another screen takes its place.
   pub fn is_replaced(&self) -> bool {
      self.call.starts_with("replace")
   }

   /// Whether it leaves without its fade.
   pub fn is_at_once(&self) -> bool {
      self.call.ends_with("_now")
   }

   /// What comes after, on one line.
   pub fn text(&self) -> String {
      let next = match (self.is_replaced(), self.next.as_str()) {
         (false, _) => return self.call.clone(),
         (true, "") => "(no next screen)",
         (true, next) => next,
      };
      format!("{} -> {next}", self.call)
   }
}

/// A plan's exit.
pub fn exit_of(plan: &Json) -> Exit {
   let part = |key: &str| plan.get("exit").and_then(|exit| exit.get(key));
   Exit {
      call: part("call").map_or(EXIT_CALLS[0].to_string(), plain),
      next: part("next")
         .filter(|next| next.is_true())
         .map(plain)
         .unwrap_or_default(),
   }
}

/// Checks a plan's "exit".
pub fn check_exit(exit: &Json) -> Outcome<()> {
   let has_only_known =
      |exit: &indexmap::IndexMap<String, Json>| exit.keys().all(|key| EXIT_KEYS.contains(&key.as_str()));

   if !exit.as_object().is_some_and(has_only_known) {
      refuse!("an exit is {{{}}}", EXIT_KEYS.join(", "));
   }

   let call = exit.get("call").map_or(EXIT_CALLS[0].into(), Json::clone);
   let Some(call) = call.as_text().filter(|call| EXIT_CALLS.contains(call)) else {
      refuse!("exit call {}: one of {}", repr(&call), EXIT_CALLS.join(", "));
   };

   if !has_call(call) {
      refuse!("the engine's screen.h has no {call}() (it came with a newer engine)");
   }

   if let Some(next) = exit.get("next").filter(|next| next.is_true())
      && !next.as_text().is_some_and(is_name)
   {
      refuse!("exit next {}: a plan's snake_case name", repr(next));
   }

   Ok(())
}

/// Sets how a screen leaves.
pub fn set_exit(plan: &mut Json, call: &str, next: &str) -> Outcome<()> {
   let mut exit = Json::object([("call", call.into())]);

   if call.starts_with("replace") && !next.is_empty() {
      exit.set("next", next);
   }

   check_exit(&exit)?;

   if call == EXIT_CALLS[0] {
      plan.remove("exit");
   } else {
      plan.set("exit", exit);
   }

   Ok(())
}

/// Calls of the fade a screen goes out with.
pub fn out_calls(plan: &Json) -> Outcome<usize> {
   let fade = fade_of(&transition(plan, "out"))?;
   Ok(fade_frames(fade.as_ref(), &fade_style(plan)?).len())
}

/// What happens in the frames after a screen's exit is called: how many frames after the call, and what.
pub fn exit_frames(plan: &Json) -> Outcome<Vec<(usize, String)>> {
   let exit = exit_of(plan);
   let call = &exit.call;
   let then = if exit.is_replaced() {
      let next = if exit.next.is_empty() {
         "the next screen"
      } else {
         &exit.next
      };
      format!("{next}'s setup makes its first call (what is below stays given up)")
   } else {
      "what is below resumes (a screen's setup again with resumed = true, or the field's Host::resume steps)"
         .to_string()
   };

   if exit.is_at_once() {
      let now = format!("{call}(): no out fade; the frame's other steps run, the screen leaves at its end");
      return Ok(vec![(0, now), (1, then)]);
   }

   let calls = out_calls(plan)?;
   let mut frames = Vec::new();

   if calls == 0 {
      frames.push((0, format!("{call}(): no out fade (out is none)")));
   } else {
      frames.push((
         0,
         format!("{call}(): the out fade's first call ({calls} calls, one a frame)"),
      ));
   }

   if calls > 1 {
      frames.push((calls - 1, "the out fade's last call".to_string()));
   }

   let left = calls.max(1);
   frames.push((
      left,
      "the screen leaves (Screen::leave(false)); nothing else runs".to_string(),
   ));
   frames.push((left + 1, then));
   Ok(frames)
}
