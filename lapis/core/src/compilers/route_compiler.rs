//! Compiles move routes: the steps a map object or a script walks, one word list per step.

use super::event_compiler::DIRECTIONS;
use super::manifests::shown;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::python_text::{self, BY_PREFIX, whole_number};
use crate::refuse;

/// Fastest movement speed (2 is walking).
pub const MAX_SPEED: i64 = 4;

/// Highest movement frequency (3 is the default).
pub const MAX_FREQUENCY: i64 = 5;

/// Movement options with their bits.
pub const OPTIONS: [(&str, i64); 5] = [
   ("walk_anim", 1),
   ("step_anim", 2),
   ("direction_fix", 4),
   ("through", 8),
   ("on_top", 16),
];

/// Options when none are given: the walking animation.
pub const DEFAULT_OPTIONS: i64 = 1;

const REPEAT: u8 = 1;
const SKIP: u8 = 2;

/// Longest route, in bytes.
const MAX_BYTES: usize = 4096;

const MAX_COUNT: i64 = 255;
const MAX_JUMP: i64 = 8;
const MAX_WAIT: i64 = 65535;
const MAX_ARGUMENT: i64 = 255;

/// Speed of a walk in place that names none.
const WALKING: i64 = 2;

/// Words of a step with one argument.
const ONE_ARGUMENT: usize = 2;

/// Words of a step with two arguments.
const TWO_ARGUMENTS: usize = 3;

/// What a step does, in the engine's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Op {
   End,
   Move,
   Random,
   Toward,
   Away,
   Forward,
   Backward,
   Jump,
   Wait,
   Face,
   TurnRight,
   TurnLeft,
   TurnAround,
   TurnRandom,
   FaceToward,
   FaceAway,
   Flag,
   Speed,
   Frequency,
   Option,
   Sprite,
   Visible,
   InPlace,
   FaceOriginal,
   Game,
}

/// Steps without an argument.
const PLAIN: [(&str, Op); 5] = [
   ("random", Op::Random),
   ("toward", Op::Toward),
   ("away", Op::Away),
   ("forward", Op::Forward),
   ("backward", Op::Backward),
];

const TURNS: [(&str, Op); 4] = [
   ("right", Op::TurnRight),
   ("left", Op::TurnLeft),
   ("around", Op::TurnAround),
   ("random", Op::TurnRandom),
];

/// Where a step may face besides the directions.
const FACES: [(&str, Op); 3] = [
   ("toward", Op::FaceToward),
   ("away", Op::FaceAway),
   ("original", Op::FaceOriginal),
];

/// Steps that take time: a repeating route needs one.
const TIMED: [Op; 9] = [
   Op::Move,
   Op::Random,
   Op::Toward,
   Op::Away,
   Op::Forward,
   Op::Backward,
   Op::Jump,
   Op::Wait,
   Op::InPlace,
];

/// Why a route does not compile.
#[derive(Clone, Debug)]
pub enum RouteError {
   /// The route breaks a rule.
   Rule(StudioError),
   /// A name in it is not known; the message is the lookup's own.
   Name(StudioError),
}

impl From<StudioError> for RouteError {
   fn from(error: StudioError) -> Self {
      Self::Rule(error)
   }
}

macro_rules! break_rule {
   ($($part:tt)*) => {
      return Err(RouteError::Rule(StudioError::new(format!($($part)*))))
   };
}

/// Gives the number of a step that is known by name only.
type StepNumber<'a> = &'a dyn Fn(&str) -> Outcome<i64>;

/// How the names in a route become numbers.
pub struct RouteNames<'a> {
   /// A flag's number.
   pub flag: &'a dyn Fn(&str) -> Outcome<i64>,
   /// The key of a "sprite:NAME".
   pub sprite: &'a dyn Fn(&str) -> Outcome<u32>,
   /// The number of a game's own step; none where the scripts' declarations are not known.
   pub step: Option<StepNumber<'a>>,
}

/// Splits a step into its words.
pub fn words_of(step: &Json) -> Outcome<Vec<&str>> {
   match step.as_text() {
      Some(text) => Ok(python_text::words(text)),
      None => refuse!("a step is a string, got {}", shown(Some(step))),
   }
}

fn number(word: &str, lowest: i64, highest: i64, what: &str) -> Outcome<i64> {
   let Some(value) = whole_number(word, BY_PREFIX) else {
      refuse!("{what} must be a number, got {}", repr_text(word));
   };

   match i64::try_from(value) {
      Ok(value) if (lowest..=highest).contains(&value) => Ok(value),
      _ => refuse!("{what} must be {lowest}-{highest}, got {value}"),
   }
}

fn direction(word: &str) -> Option<u8> {
   DIRECTIONS
      .iter()
      .position(|known| *known == word)
      .map(|at| at as u8)
}

fn listed(words: &[(&str, Op)]) -> String {
   words.iter().map(|(word, _)| *word).collect::<Vec<_>>().join(", ")
}

/// Compiles one step.
pub fn step(words: &[&str], names: &RouteNames) -> Result<Vec<u8>, RouteError> {
   let Some((&word, given)) = words.split_first() else {
      break_rule!("empty step");
   };

   if let Some(way) = direction(word) {
      let count = match given {
         [] => 1,
         [count] => number(count, 1, MAX_COUNT, &format!("{word} count"))?,
         _ => break_rule!("{word} takes at most a count"),
      };
      return Ok(vec![Op::Move as u8, way, count as u8]);
   }

   let shows = match word {
      "show" => Some(1),
      "hide" => Some(0),
      _ => None,
   };
   let plain = PLAIN
      .iter()
      .find(|(known, _)| *known == word)
      .map(|(_, op)| vec![*op as u8]);

   if let Some(code) = plain.or(shows.map(|shown| vec![Op::Visible as u8, shown])) {
      if !given.is_empty() {
         break_rule!("{word} takes nothing");
      }

      return Ok(code);
   }

   if let Some((_, bit)) = OPTIONS.iter().find(|(known, _)| *known == word) {
      return match given {
         ["on"] => Ok(vec![Op::Option as u8, *bit as u8, 1]),
         ["off"] => Ok(vec![Op::Option as u8, *bit as u8, 0]),
         _ => break_rule!("{word} takes on or off"),
      };
   }

   match word {
      "jump" => {
         let [dx, dy] = given else {
            break_rule!("jump takes dx and dy");
         };
         let dx = number(dx, -MAX_JUMP, MAX_JUMP, "jump dx")?;
         let dy = number(dy, -MAX_JUMP, MAX_JUMP, "jump dy")?;
         Ok(vec![Op::Jump as u8, dx as i8 as u8, dy as i8 as u8])
      }
      "wait" => {
         let [frames] = given else {
            break_rule!("wait takes frames");
         };
         let frames = number(frames, 1, MAX_WAIT, "wait frames")? as u16;
         Ok(with_bytes(Op::Wait, &frames.to_le_bytes()))
      }
      "face" => {
         if let [way] = given {
            let other = FACES
               .iter()
               .find(|(known, _)| known == way)
               .map(|(_, op)| vec![*op as u8]);

            if let Some(code) = direction(way).map(|way| vec![Op::Face as u8, way]).or(other) {
               return Ok(code);
            }
         }

         break_rule!("face takes one of {}, {}", DIRECTIONS.join(", "), listed(&FACES))
      }
      "turn" => {
         let turn = |[way]: &[&str; 1]| TURNS.iter().find(|(known, _)| known == way);
         match given.first_chunk().filter(|_| given.len() == 1).and_then(turn) {
            Some((_, op)) => Ok(vec![*op as u8]),
            None => break_rule!("turn takes one of {}", listed(&TURNS)),
         }
      }
      "set" | "clear" => {
         let [flag] = given else {
            break_rule!("{word} takes a flag name");
         };
         let mut code = with_bytes(
            Op::Flag,
            &((names.flag)(flag).map_err(RouteError::Name)? as u16).to_le_bytes(),
         );
         code.push(u8::from(word == "set"));
         Ok(code)
      }
      "speed" => {
         let [speed] = given else {
            break_rule!("speed takes 1-4");
         };
         Ok(vec![Op::Speed as u8, number(speed, 1, MAX_SPEED, "speed")? as u8])
      }
      "frequency" => {
         let [frequency] = given else {
            break_rule!("frequency takes 1-5");
         };
         let frequency = number(frequency, 1, MAX_FREQUENCY, "frequency")?;
         Ok(vec![Op::Frequency as u8, frequency as u8])
      }
      "sprite" => match given {
         [sprite] if sprite.starts_with("sprite:") => Ok(with_bytes(
            Op::Sprite,
            &(names.sprite)(sprite).map_err(RouteError::Name)?.to_le_bytes(),
         )),
         _ => break_rule!("sprite takes sprite:NAME"),
      },
      "in_place" => {
         let is_whole = [ONE_ARGUMENT, TWO_ARGUMENTS].contains(&words.len());
         let Some(way) = given.first().and_then(|way| direction(way)).filter(|_| is_whole) else {
            break_rule!("in_place takes a direction and a speed (1-4)");
         };
         let speed = match given.get(1) {
            Some(speed) => number(speed, 1, MAX_SPEED, "in_place speed")?,
            None => WALKING,
         };
         Ok(vec![Op::InPlace as u8, way, speed as u8])
      }
      "step" => {
         if ![ONE_ARGUMENT, TWO_ARGUMENTS].contains(&words.len()) {
            break_rule!("step takes a game route step's name and an optional argument");
         }

         let Some(step_id) = names.step else {
            break_rule!("game route steps need the scripts' step declarations");
         };
         let argument = match given.get(1) {
            Some(argument) => number(argument, 0, MAX_ARGUMENT, "step argument")?,
            None => 0,
         };
         Ok(vec![
            Op::Game as u8,
            step_id(given[0]).map_err(RouteError::Name)? as u8,
            argument as u8,
         ])
      }
      _ => break_rule!("unknown step {}", repr_text(word)),
   }
}

fn with_bytes(op: Op, bytes: &[u8]) -> Vec<u8> {
   let mut code = vec![op as u8];
   code.extend_from_slice(bytes);
   code
}

/// Compiles a route.
pub fn compile(
   steps: &[Vec<&str>],
   repeats: bool,
   skips: bool,
   names: &RouteNames,
) -> Result<Vec<u8>, RouteError> {
   let mut code = vec![if repeats { REPEAT } else { 0 } | if skips { SKIP } else { 0 }];
   let mut takes_time = false;

   for (i, words) in steps.iter().enumerate() {
      let step = step(words, names).map_err(|e| match e {
         RouteError::Rule(e) => RouteError::Rule(StudioError::new(format!(
            "step {} ({}): {e}",
            i + 1,
            words.join(" ")
         ))),
         named => named,
      })?;
      takes_time |= TIMED.iter().any(|&op| op as u8 == step[0]);
      code.extend(step);
   }

   if repeats && !takes_time {
      break_rule!("a repeating route needs a step that takes time (a move, jump or wait)");
   }

   code.push(Op::End as u8);

   if code.len() > MAX_BYTES {
      break_rule!("route is {} bytes; at most {MAX_BYTES}", code.len());
   }

   Ok(code)
}
