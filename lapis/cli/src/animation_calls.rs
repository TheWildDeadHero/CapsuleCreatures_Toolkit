//! The calls of [`crate::compiler_calls`] that try the animation tools.

use std::path::Path;

use studio_core::Outcome;
use studio_core::animation::affine::{self, EngineNumbers};
use studio_core::animation::bank::Bank;
use studio_core::animation::bank_text;
use studio_core::animation::scanline::{self, Effect, Screen};
use studio_core::animation::script_player::{self, Lifetime, RunSettings};
use studio_core::json::Json;

/// Runs a call, or tells that it has another name.
pub fn one(name: &str, call: &Json) -> Option<Outcome<Json>> {
   match name {
      "canim" => Some(script(call)),
      "affine" => Some(affine_animation(call)),
      "scanline" => Some(scanline_effect(call)),
      _ => None,
   }
}

fn hex(bytes: &[u8]) -> Json {
   bytes
      .iter()
      .map(|byte| format!("{byte:02x}"))
      .collect::<String>()
      .into()
}

fn script(call: &Json) -> Outcome<Json> {
   let bytes = match call.text("bytes") {
      Some(digits) => (0..digits.len() / 2)
         .filter_map(|at| u8::from_str_radix(&digits[at * 2..at * 2 + 2], 16).ok())
         .collect(),
      None => {
         let folder = Path::new(call.text("folder").unwrap_or_default());
         let indexed = call.get("indexed").and_then(Json::as_bool).unwrap_or(false);
         bank_text::assemble(call.text("text").unwrap_or_default(), indexed, folder)?
      }
   };
   let bank = Bank::read(&bytes)?;
   let problems = bank.problems();
   let text = bank_text::disassemble(&bank).unwrap_or_else(|problem| problem.to_string());
   let settings = RunSettings {
      lifetimes: script_player::sandbox_lifetimes(),
      default_lifetime: Lifetime {
         frames: call.integer("life").unwrap_or(1),
         ..Lifetime::default()
      },
      sound_busy: call.integer("busy").unwrap_or_default(),
      script: call.integer("script").unwrap_or_default() as usize,
   };
   let run = script_player::run_script(&bank, settings, script_player::DEFAULT_MAX_FRAMES);
   let states = run.states.iter().map(|state| {
      let stack: Vec<String> = state.stack.iter().map(usize::to_string).collect();
      let ran: Vec<String> = state.ran.iter().map(usize::to_string).collect();
      let arguments: Vec<String> = state.arguments.iter().map(i64::to_string).collect();
      format!(
         "{} {} {} {} {} [{}] [{}] {} {} [{}] {}",
         state.frame,
         state.next,
         u8::from(state.waiting),
         state.frames_to_wait,
         u8::from(state.active),
         arguments.join(","),
         stack.join(","),
         state.visuals,
         state.sounds,
         ran.join(","),
         state.error
      )
   });
   let events = run.events.iter().map(|event| {
      format!(
         "{} {} {} {} {} {}",
         event.frame, event.lane, event.address, event.name, event.text, event.note
      )
   });
   let visuals = run.visuals.iter().map(|visual| {
      format!(
         "{} {} {} {} {}",
         visual.lane,
         visual.name,
         visual.made,
         visual.finished.unwrap_or(-1),
         visual.address
      )
   });
   Ok(Json::object([
      ("bytes", hex(&bytes)),
      ("problems", Json::array(problems)),
      ("text", text.into()),
      ("cpp", bank_text::to_cpp(&bytes, "bank")?.into()),
      ("states", Json::array(states)),
      ("events", Json::array(events)),
      ("visuals", Json::array(visuals)),
   ]))
}

fn affine_animation(call: &Json) -> Outcome<Json> {
   let numbers = EngineNumbers::read()?;
   let data = call.get("data").cloned().unwrap_or_else(affine::sample);
   let problems = affine::problems(&data, &numbers);
   let cpp = affine::export_cpp(&data, &numbers, "x.json").unwrap_or_else(|problem| problem.to_string());
   let animations = data.entries("anims").iter().map(|animation| {
      let steps = affine::simulate(animation.entries("cmds"), affine::DEFAULT_STEPS, &numbers);
      match steps {
         Err(problem) => Json::from(problem.message()),
         Ok(steps) => Json::array(steps.iter().map(|step| {
            let matrix = &step.matrix;
            let picture = affine::render_sprite(matrix, "ball", step.step % 2 == 0);
            let sum: usize = picture
               .rgba
               .iter()
               .enumerate()
               .map(|(at, &byte)| (at + 1) * usize::from(byte))
               .sum();
            format!(
               "{} {} {} {} {} {} {} {} {} {} {} {} {} {sum}",
               step.step,
               step.command,
               step.delay,
               step.repeats,
               step.x_scale,
               step.y_scale,
               step.rotation,
               matrix.pa,
               matrix.pb,
               matrix.pc,
               matrix.pd,
               u8::from(step.ended),
               step.problem
            )
         })),
      }
   });
   Ok(Json::object([
      ("problems", Json::array(problems)),
      ("cpp", cpp.into()),
      ("steps", Json::array(animations)),
   ]))
}

fn scanline_effect(call: &Json) -> Outcome<Json> {
   let screen = Screen::read();
   let read = |key: &str| call.integer(key).unwrap_or_default();
   let effect = Effect {
      register: call.text("register").unwrap_or_default().to_string(),
      source: call.text("source").unwrap_or_default().to_string(),
      start_line: read("start_line"),
      end_line: read("end_line"),
      frequency: read("frequency"),
      amplitude: read("amplitude"),
      delay: read("delay"),
      base: read("base"),
      period: read("period"),
      speed: read("speed"),
      radius: read("radius"),
      growth: read("growth"),
   };
   let problems = effect.problems(&screen);

   if !problems.is_empty() {
      return Ok(Json::array(problems));
   }

   const FRAMES: usize = 12;
   let tables = effect.tables(&screen, FRAMES)?;
   let last = tables.last().map_or(&[][..], Vec::as_slice);
   let picture = scanline::render(&screen, &effect.register, last);
   let colors = picture
      .rgba
      .as_chunks::<4>()
      .0
      .iter()
      .flat_map(|pixel| &pixel[..3]);
   let sum: usize = colors
      .enumerate()
      .map(|(at, &byte)| (at + 1) * usize::from(byte))
      .sum();
   Ok(Json::Array(vec![
      Json::array(tables.into_iter().map(Json::array)),
      sum.into(),
   ]))
}
