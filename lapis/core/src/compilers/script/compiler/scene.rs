//! The statements about what is on screen and who moves: routes, warps, the camera, colors, timers and time.

use std::cell::RefCell;

use super::{Compiler, Script, names_or};
use crate::compilers::manifests::asset_key;
use crate::compilers::route_compiler::{self, RouteError, RouteNames};
use crate::compilers::script::declarations::number_of;
use crate::compilers::script::diagnostics::Place;
use crate::compilers::script::emitter::Emitter;
use crate::compilers::script::implicit::MAX_DARKNESS;
use crate::compilers::script::tree::{Action, Operand, Route, Statement, Warp};
use crate::error::StudioError;
use crate::json::repr_text;

/// Most digits a player types.
const MAX_INPUT_DIGITS: i64 = 9;

/// The highest code of a key.
const MAX_KEY_CODE: i64 = 10;

/// The highest speed of a scroll.
const MAX_SCROLL_SPEED: i64 = 4;

/// The direction byte of a scroll back to the player.
const SCROLL_BACK: i64 = 4;

/// The highest value of a color's channel.
const MAX_CHANNEL: i64 = 31;

/// The highest strength of a tint.
const MAX_TINT_STRENGTH: i64 = 16;

/// Most frames of an effect.
const MAX_EFFECT_FRAMES: i64 = 65535;

/// Most pixels the screen shakes by.
const MAX_SHAKE_POWER: i64 = 8;

/// Most seconds of the timer.
const MAX_TIMER_SECONDS: i64 = 5999;

/// Vehicles a world may have, for a class number without a world.
const MAX_VEHICLES: usize = 8;

/// The base of the digits a player types.
const DECIMAL: i64 = 10;

/// The transition a warp has by itself.
const OWN_TRANSITION: &str = "default";

/// The word of a route step the game declares.
const GAME_STEP: &str = "step";

/// The bytes of a route that could not be compiled.
const NO_ROUTE: [u8; 2] = [0, 0];

impl Compiler<'_> {
   /// Writes a statement of the scene. Gives whether it is one.
   pub(super) fn scene_statement(
      &mut self,
      out: &mut Emitter,
      statement: &Statement,
      script: &mut Script,
   ) -> bool {
      let place = &statement.place;

      match &statement.action {
         Action::Route(route) => {
            self.route(out, place, route);
            script.waits |= !route.goes_on;
         }
         Action::WaitMoves(object) => {
            match object {
               Some(object) => {
                  self.check_object(object, place, true);
                  out.op("WaitObject");
                  self.emit_operand(out, object);
               }
               None => out.op("WaitMoves"),
            }

            script.waits = true;
         }
         Action::InputNumber { digits, name } => {
            if !(1..=MAX_INPUT_DIGITS).contains(digits) {
               self.error(place, "input_number takes 1-9 digits");
            }

            let number = self.variable(name, place);
            let kept = (*digits).clamp(1, MAX_INPUT_DIGITS);
            let highest = DECIMAL.pow(kept as u32) - 1;
            self.check_span(name, place, (0, highest), &format!("{digits} digits"));
            out.op("InputNumber");
            out.u16(number);
            out.u8(kept);
            script.waits = true;
         }
         Action::WaitKey(name) => {
            let number = self.variable(name, place);
            self.check_span(name, place, (1, MAX_KEY_CODE), "a key code");
            out.op("WaitKey");
            out.u16(number);
            script.waits = true;
         }
         Action::MessagePosition(position) => {
            out.op("MessagePos");
            out.u8(i64::from(*position));
         }
         Action::WarpTo { slot, transition } => {
            out.op("WarpTo");
            out.u8(i64::from(*slot));
            self.emit_transition(out, transition);
            script.waits = true;
         }
         Action::Warp(warp) => {
            self.warp(out, place, warp);
            script.waits |= !warp.goes_on;
         }
         Action::Place { object, x, y, facing } => {
            self.check_object(object, place, false);

            if object.is_object("camera") {
               self.error(place, "place takes a map object or the player");
            }

            out.op("Place");
            self.emit_operands(out, [object, x, y]);
            out.u8(facing.map_or(self.constant("kKeepFacing"), i64::from));
         }
         Action::Scroll {
            direction,
            cells,
            speed,
         } => {
            if !(1..=MAX_SCROLL_SPEED).contains(speed) {
               self.error(place, "scroll speed is 1-4");
            }

            out.op("Scroll");
            out.u8(direction.map_or(SCROLL_BACK, i64::from));
            self.emit_operand(out, cells);
            out.u8((*speed).clamp(1, MAX_SCROLL_SPEED));
            script.waits = true;
         }
         Action::Tint {
            color,
            strength,
            frames,
         } => {
            self.check_color("tint", color, place);

            if !(0..=MAX_TINT_STRENGTH).contains(strength) {
               self.error(place, "tint strength is 0-16");
            }

            if !(0..=MAX_EFFECT_FRAMES).contains(frames) {
               self.error(place, "tint frames are 0-65535");
            }

            out.op("Tint");
            emit_color(out, color);
            out.u8((*strength).clamp(0, MAX_TINT_STRENGTH));
            out.u16(*frames);
         }
         Action::Flash { color, frames } => {
            self.check_color("flash", color, place);

            if !(1..=MAX_EFFECT_FRAMES).contains(frames) {
               self.error(place, "flash frames are 1-65535");
            }

            out.op("Flash");
            emit_color(out, color);
            out.u16(*frames);
         }
         Action::Shake { power, frames } => {
            if !(1..=MAX_SHAKE_POWER).contains(power) || !(1..=MAX_EFFECT_FRAMES).contains(frames) {
               self.error(place, "shake takes a power of 1-8 pixels and 1-65535 frames");
            }

            out.op("Shake");
            out.u8(*power);
            out.u16(*frames);
         }
         Action::TimerStart(seconds) => {
            if self
               .value(seconds)
               .is_some_and(|seconds| !(1..=MAX_TIMER_SECONDS).contains(&seconds))
            {
               self.error(place, "timer start takes 1-5999 seconds");
            }

            out.op("TimerStart");
            self.emit_operand(out, seconds);
         }
         Action::TimerStop => out.op("TimerStop"),
         Action::Encounters(on) => {
            out.op("Encounters");
            out.u8(i64::from(*on));
         }
         Action::EncountersRoll { method, result } => {
            out.op("Encounters");
            out.u8(self.constant("kEncountersRoll"));
            self.emit_operand(out, method);
            let number = self.variable(result, place);
            out.u16(number);
         }
         Action::Vehicle { name, index } => self.vehicle(out, place, name.as_deref(), *index),
         Action::Darkness { level, fades } => {
            let darkest = self
               .around
               .world
               .as_ref()
               .map_or(MAX_DARKNESS, |world| world.darkest);

            if let Some(level) = self.value(level).filter(|level| !(0..=darkest).contains(level)) {
               self.error(
                  place,
                  format!("darkness: level {level} (0 lit to {darkest}, the world's darkest)"),
               );
            }

            out.op(if *fades { "DarknessFade" } else { "Darkness" });
            self.emit_operand(out, level);
         }
         Action::Scene { word, kind, operands } => {
            let (opcode, kinds) = match *word {
               "map" => ("MapView", "MapViewOp"),
               "animation" => ("Animation", "AnimationOp"),
               "camera" => ("Camera", "CameraOp"),
               "picture" => ("Picture", "PictureOp"),
               _ => ("Screen", ""),
            };
            out.op(opcode);

            if let Some(kind) = kind {
               out.word(kinds, &kind.text);
            }

            self.emit_operands(out, operands);
         }
         Action::Clock { kind, hours, result } => {
            out.op("Clock");
            out.u8(i64::from(kind.index));

            if kind.text == "events" {
               out.u8(i64::from(result.is_some()));
            }

            self.emit_result(out, result.as_ref(), place);
            self.emit_operands(out, hours);
         }
         _ => return false,
      }

      true
   }

   /// Writes the variable a statement answers into, where it names one.
   pub(super) fn emit_result(&mut self, out: &mut Emitter, result: Option<&String>, place: &Place) {
      if let Some(result) = result {
         let number = self.variable(result, place);
         out.u16(number);
      }
   }

   /// Writes how the screen changes.
   pub(super) fn emit_transition(&mut self, out: &mut Emitter, transition: &str) {
      if transition == OWN_TRANSITION {
         out.u8(self.constant("kTransitionDefault"));
      } else {
         out.word("Transition", transition);
      }
   }

   /// The key of a map a statement leads to.
   pub(super) fn map_key(&mut self, statement: &str, map: &str, place: &Place) -> i64 {
      if self.around.maps.as_ref().is_some_and(|maps| !maps.contains(map)) {
         self.error(
            place,
            format!("{statement}: {} is not a map of the world", repr_text(map)),
         );
      }

      i64::from(asset_key("map", map, "map").unwrap_or(0))
   }

   fn warp(&mut self, out: &mut Emitter, place: &Place, warp: &Warp) {
      let key = self.map_key("warp", &warp.map, place);
      out.op("Warp");
      out.u32(key);
      self.emit_operands(out, [&warp.x, &warp.y]);
      let facing = warp.facing.map_or(self.constant("kKeepFacing"), i64::from);
      let goes_on = if warp.goes_on {
         self.constant("kWarpNoWait")
      } else {
         0
      };
      out.u8(facing | goes_on);
      self.emit_transition(out, &warp.transition);
   }

   fn check_color(&mut self, what: &str, color: &[i64], place: &Place) {
      if color.iter().any(|channel| !(0..=MAX_CHANNEL).contains(channel)) {
         self.error(place, format!("{what} colors are 0-31 (red, green, blue)"));
      }
   }

   fn vehicle(&mut self, out: &mut Emitter, place: &Place, name: Option<&str>, index: i64) {
      let known = self.around.vehicles.as_deref();
      let mut index = index;

      if let Some(name) = name {
         index = known
            .and_then(|known| known.iter().position(|vehicle| vehicle == name))
            .unwrap_or(0) as i64;

         match known {
            None => self.error(
               place,
               format!("vehicle {name}: class names need the manifest's world (or give a class number)"),
            ),
            Some(known) if !known.iter().any(|vehicle| vehicle == name) => self.error(
               place,
               format!(
                  "vehicle: {} is not a vehicle class of the world ({})",
                  repr_text(name),
                  known.join(", ")
               ),
            ),
            Some(_) => {}
         }
      }

      let count = known.map_or(MAX_VEHICLES, <[String]>::len) as i64;

      if !(0..count).contains(&index) {
         self.error(
            place,
            format!("vehicle: class {index} does not exist (0-{})", count - 1),
         );
         index = 0;
      }

      out.op("Vehicle");
      out.u8(index);
   }

   fn route(&mut self, out: &mut Emitter, place: &Place, route: &Route) {
      self.check_object(&route.object, place, false);

      if route.repeats && route.object.is_object("player") {
         self.error(place, "the player cannot take a repeating route");
      }

      let movement = route.movement.as_ref().map(|name| {
         let known = self.declarations.movements.get(name).cloned();

         if known.is_none() {
            self.error(place, format!("unknown movement {}", repr_text(name)));
         }

         known
      });
      let (steps, at) = match &movement {
         None => (route.steps.as_slice(), place),
         Some(None) => (&[][..], place),
         Some(Some(movement)) => (movement.value.as_slice(), &movement.place),
      };
      let steps: Vec<Vec<&str>> = steps
         .iter()
         .map(|words| words.iter().map(String::as_str).collect())
         .collect();
      let code = self.route_code(&steps, route, place).unwrap_or_else(|problem| {
         self.error(at, format!("route: {}", self.route_problem(&steps, problem)));
         NO_ROUTE.to_vec()
      });

      out.op("Route");
      self.emit_operand(out, &route.object);
      out.u8(if route.goes_on {
         self.constant("kRouteNoWait")
      } else {
         0
      });
      out.u16(code.len() as i64);
      out.code.extend(code);
   }

   /// Compiles the steps; flags and sprites that are not known are reported at the statement.
   fn route_code(
      &mut self,
      steps: &[Vec<&str>],
      route: &Route,
      place: &Place,
   ) -> Result<Vec<u8>, RouteError> {
      // The route compiler's lookups cannot change the compiler while it runs, so they share it.
      let compiler = RefCell::new(self);
      let names = RouteNames {
         flag: &|name| Ok(compiler.borrow_mut().flag(name, place)),
         sprite: &|name| Ok(compiler.borrow_mut().key_of(name, "route sprite", place)),
         step: Some(&|name| {
            let compiler = compiler.borrow();
            number_of(&compiler.declarations.steps, name).ok_or_else(|| {
               let shown = repr_text(name);
               StudioError::new(format!(
                  "unknown game route step {shown} (declare it with 'step {name};')"
               ))
            })
         }),
      };
      route_compiler::compile(steps, route.repeats, route.skips, &names)
   }

   /// What is wrong with a route. Only the names of the game's own steps end a route early: the first one that is not
   /// declared is the step the message is about.
   fn route_problem(&self, steps: &[Vec<&str>], problem: RouteError) -> String {
      match problem {
         RouteError::Rule(e) => e.message().to_string(),
         RouteError::Name(e) => {
            let is_unknown = |words: &Vec<&str>| {
               let name = words.get(1).filter(|_| words[0] == GAME_STEP);
               name.is_some_and(|name| !self.declarations.steps.contains_key(*name))
            };
            let at = steps.iter().position(is_unknown).unwrap_or(0);
            format!("step {} ({}): {}", at + 1, steps[at].join(" "), e.message())
         }
      }
   }

   /// The place of a name among those a manifest gives; an error when it is not there.
   pub(super) fn index_of(
      &mut self,
      names: &[impl AsRef<str>],
      name: &str,
      place: &Place,
      message: impl FnOnce(&str) -> String,
      none: &str,
   ) -> i64 {
      let found = names.iter().position(|known| known.as_ref() == name);

      if found.is_none() {
         self.error(place, message(&names_or(names, none)));
      }

      found.unwrap_or(0) as i64
   }

   /// Writes operands that may be missing.
   pub(super) fn emit_maybe(&mut self, out: &mut Emitter, operand: Option<&Operand>) {
      self.emit_operands(out, operand);
   }
}

fn emit_color(out: &mut Emitter, color: &[i64]) {
   for channel in color {
      out.u8(channel & MAX_CHANNEL);
   }
}
