//! Affine animations: the frames, loops and jumps that turn and scale a sprite, checked, simulated step by step as the
//! engine runs them, and written as C++.

use std::path::Path;

use crate::compilers::PixelImage;
use crate::compilers::font_compiler::system_message;
use crate::engine;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::python_text;
use crate::refuse;

/// The schema of an affine animation file.
pub const SCHEMA: &str = "capsule.affine-anims/1";
/// The suffix of an affine animation file.
pub const FILE_SUFFIX: &str = ".affine.json";

/// The commands of an animation.
pub const COMMANDS: [&str; 4] = [FRAME, LOOP, JUMP, END];
/// Changes the scale and rotation over some steps, or sets them.
pub const FRAME: &str = "frame";
/// Repeats the commands above it.
pub const LOOP: &str = "loop";
/// Goes on at another command.
pub const JUMP: &str = "jump";
/// Stops the animation.
pub const END: &str = "end";

/// The engine's header of affine animations.
const AFFINE_HEADER: &str = "capsule/screen/affine.h";
/// The engine's header with the sine table.
const TRIG_HEADER: &str = "capsule/core/trig.h";
/// Rotations of a command are the high byte of an angle.
const ROTATION_SHIFT: i64 = 8;
/// 1.0 squared in the engine's scale numbers.
const ONE_SQUARED: i64 = 0x1_0000;
/// Values of a 16-bit word.
const WORD_VALUES: i64 = 0x1_0000;
const BYTE_MAX: i64 = 0xFF;
/// Entries of the sine table's quarter turn, less the last one.
const QUARTER_STEPS: usize = 64;
/// A quarter turn as an angle.
const QUARTER_TURN: i64 = 0x4000;
/// Steps a simulation shows.
pub const DEFAULT_STEPS: usize = 120;
/// Loops a step may follow before it counts as endless.
const MAX_CHAIN: usize = 256;

/// Numbers of the engine's headers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineNumbers {
   type_loop: i64,
   type_jump: i64,
   type_end: i64,
   /// The scale that leaves a sprite as it is.
   pub scale_one: i64,
   q14_shift: i64,
   quarter_sine: Vec<i64>,
}

impl EngineNumbers {
   /// Reads them from the engine.
   pub fn read() -> Outcome<Self> {
      const LOOP_TYPE: i64 = 0x7FFD;
      const JUMP_TYPE: i64 = 0x7FFE;
      const END_TYPE: i64 = 0x7FFF;
      const Q14_SHIFT: i64 = 14;
      let quarter_sine = sine_table()?;

      if quarter_sine.len() != QUARTER_STEPS + 1 {
         refuse!(
            "the engine's sine table has {} entries, not {}",
            quarter_sine.len(),
            QUARTER_STEPS + 1
         );
      }

      Ok(Self {
         type_loop: engine::header_constant(AFFINE_HEADER, "kTypeLoop", LOOP_TYPE),
         type_jump: engine::header_constant(AFFINE_HEADER, "kTypeJump", JUMP_TYPE),
         type_end: engine::header_constant(AFFINE_HEADER, "kTypeEnd", END_TYPE),
         scale_one: scale_one(),
         q14_shift: engine::header_constant(TRIG_HEADER, "kQ14Shift", Q14_SHIFT),
         quarter_sine,
      })
   }

   /// The sine of an angle, 14 bits after the point.
   pub fn sine(&self, angle: i64) -> i64 {
      const STEP_MASK: usize = QUARTER_STEPS - 1;
      let step = (angle.rem_euclid(WORD_VALUES) >> ROTATION_SHIFT) as usize;
      let quadrant = step / QUARTER_STEPS;
      let at = step & STEP_MASK;
      let value = if quadrant & 1 == 1 {
         self.quarter_sine[QUARTER_STEPS - at]
      } else {
         self.quarter_sine[at]
      };

      if quadrant >= 2 { -value } else { value }
   }

   fn cosine(&self, angle: i64) -> i64 {
      self.sine(angle + QUARTER_TURN)
   }
}

fn scale_one() -> i64 {
   const SCALE_ONE: i64 = 0x100;
   engine::header_constant(AFFINE_HEADER, "kScaleOne", SCALE_ONE)
}

fn sine_table() -> Outcome<Vec<i64>> {
   let read = || {
      let text = std::fs::read_to_string(engine::root().ok()?.join("include").join(TRIG_HEADER)).ok()?;
      let (_, table) = text.split_once("kQuarterSineQ14[")?;
      let table = table.split_once('{')?.1.split_once('}')?.0;
      let numbers = table.split(|c: char| c != '-' && !c.is_ascii_digit());
      Some(numbers.filter_map(|number| number.parse().ok()).collect())
   };

   match read() {
      Some(numbers) => Ok(numbers),
      None => refuse!("the engine's sine table (include/{TRIG_HEADER}) cannot be read"),
   }
}

/// A number as the engine keeps it in 16 bits.
pub fn s16(value: i64) -> i64 {
   (value as i16).into()
}

fn inverse_scale(scale: i64) -> i64 {
   if scale == 0 { 0 } else { s16(ONE_SQUARED / scale) }
}

/// The four numbers the hardware turns a sprite with, 8 bits after the point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Matrix {
   /// How far the picture's x goes along a line.
   pub pa: i64,
   /// How far the picture's x goes from line to line.
   pub pb: i64,
   /// How far the picture's y goes along a line.
   pub pc: i64,
   /// How far the picture's y goes from line to line.
   pub pd: i64,
}

impl Matrix {
   fn of(numbers: &EngineNumbers, x_scale: i64, y_scale: i64, rotation: i64) -> Self {
      let (x, y) = (inverse_scale(x_scale), inverse_scale(y_scale));
      let (sine, cosine) = (numbers.sine(rotation), numbers.cosine(rotation));
      let shifted = |value: i64| s16(value >> numbers.q14_shift);
      Self {
         pa: shifted(x * cosine),
         pb: shifted(-x * sine),
         pc: shifted(y * sine),
         pd: shifted(y * cosine),
      }
   }
}

/// A command as the engine stores it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EngineCommand {
   a: i64,
   b: i64,
   c: i64,
   d: i64,
}

/// A number the way Python's `int()` takes it: texts of digits and decimals too.
fn number(entry: &Json, key: &str) -> Outcome<i64> {
   const DECIMAL: u32 = 10;
   let value = match entry.get(key) {
      None => return Ok(0),
      Some(value) => value,
   };

   match value {
      Json::Integer(number) => Ok(*number),
      Json::Bool(flag) => Ok((*flag).into()),
      Json::Decimal(number) => Ok(*number as i64),
      Json::Text(text) => {
         match python_text::whole_number(text, DECIMAL).and_then(|number| i64::try_from(number).ok()) {
            Some(number) => Ok(number),
            None => refuse!("invalid literal for int() with base 10: {}", repr_text(text)),
         }
      }
      Json::BigInteger(digits) if digits.starts_with('-') => Ok(i64::MIN),
      Json::BigInteger(_) => Ok(i64::MAX),
      other => {
         let kind = match other {
            Json::Array(_) => "list",
            Json::Object(_) => "dict",
            _ => "NoneType",
         };
         refuse!("int() argument must be a string, a bytes-like object or a real number, not '{kind}'")
      }
   }
}

impl EngineCommand {
   /// A command of a manifest, checked.
   pub fn of(entry: &Json, numbers: &EngineNumbers) -> Outcome<Self> {
      const S16: (i64, i64) = (i16::MIN as i64, i16::MAX as i64);
      const S8: (i64, i64) = (i8::MIN as i64, i8::MAX as i64);
      let name = entry.text("op").unwrap_or_default();
      let read =
         |key: &str| number(entry, key).map_err(|problem| StudioError::new(format!("{name}: {problem}")));
      let one = |kind: i64, b: i64| Self {
         a: kind,
         b,
         ..Self::default()
      };

      match name {
         FRAME => {
            let fields = [
               ("x_scale", read("x_scale")?, S16),
               ("y_scale", read("y_scale")?, S16),
               ("rotation", read("rotation")?, S8),
               ("duration", read("duration")?, (0, BYTE_MAX)),
            ];

            for (key, value, (low, high)) in fields {
               if !(low..=high).contains(&value) {
                  refuse!("frame {key} {value} is outside {low} to {high}");
               }
            }

            let [x, y, rotation, duration] = fields.map(|(_, value, _)| value);

            if [numbers.type_loop, numbers.type_jump, numbers.type_end].contains(&x) {
               refuse!("frame x_scale {x:#x} is a command type value");
            }

            Ok(Self {
               a: x,
               b: y,
               c: rotation & BYTE_MAX,
               d: duration,
            })
         }
         LOOP => {
            let count = read("count")?;

            if !(0..=BYTE_MAX).contains(&count) {
               refuse!("loop count {count} is outside 0 to {BYTE_MAX}");
            }

            Ok(one(numbers.type_loop, count))
         }
         JUMP => {
            let target = read("target")?;

            if !(0..=BYTE_MAX).contains(&target) {
               refuse!("jump target {target} is outside 0 to {BYTE_MAX}");
            }

            Ok(one(numbers.type_jump, target))
         }
         END => Ok(one(numbers.type_end, 0)),
         _ => refuse!(
            "unknown command {} (one of {})",
            repr(entry.get("op").unwrap_or(&Json::Null)),
            COMMANDS.join(", ")
         ),
      }
   }
}

/// A `frame` command.
pub fn frame(x_scale: i64, y_scale: i64, rotation: i64, duration: i64) -> Json {
   Json::object([
      ("op", FRAME.into()),
      ("x_scale", x_scale.into()),
      ("y_scale", y_scale.into()),
      ("rotation", rotation.into()),
      ("duration", duration.into()),
   ])
}

/// A command with its numbers at 0.
pub fn default_command(name: &str) -> Json {
   match name {
      FRAME => frame(0, 0, 0, 0),
      LOOP => looped(0),
      JUMP => jump(0),
      _ => Json::object([("op", END.into())]),
   }
}

fn looped(count: i64) -> Json {
   Json::object([("op", LOOP.into()), ("count", count.into())])
}

fn jump(target: i64) -> Json {
   Json::object([("op", JUMP.into()), ("target", target.into())])
}

/// A file of three animations to start from.
pub fn sample() -> Json {
   const SPIN: i64 = 4;
   const PULSE: i64 = 16;
   const PULSE_FRAMES: i64 = 8;
   const PULSE_REPEATS: i64 = 3;
   const SQUASH: i64 = 8;
   const SQUASH_FRAMES: i64 = 12;
   let one = scale_one();
   let animation = |name: &str, commands: Vec<Json>| {
      Json::object([("name", name.into()), ("cmds", Json::Array(commands))])
   };
   Json::object([
      ("schema", SCHEMA.into()),
      (
         "anims",
         Json::Array(vec![
            animation("spin", vec![frame(0, 0, SPIN, 1), jump(0)]),
            animation(
               "pulse",
               vec![
                  frame(one, one, 0, 0),
                  looped(0),
                  frame(PULSE, PULSE, 0, PULSE_FRAMES),
                  frame(-PULSE, -PULSE, 0, PULSE_FRAMES),
                  looped(PULSE_REPEATS),
                  default_command(END),
               ],
            ),
            animation(
               "squash",
               vec![
                  frame(one, one, 0, 0),
                  frame(-SQUASH, SQUASH, 0, SQUASH_FRAMES),
                  frame(SQUASH, -SQUASH, 0, SQUASH_FRAMES),
                  jump(1),
               ],
            ),
         ]),
      ),
   ])
}

fn is_identifier(name: &str) -> bool {
   let starts = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
   starts && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// What is wrong with a file; nothing for a good one.
pub fn problems(data: &Json, numbers: &EngineNumbers) -> Vec<String> {
   let shown = |value: Option<&Json>| repr(value.unwrap_or(&Json::Null));
   let mut found = Vec::new();

   if data.text("schema") != Some(SCHEMA) {
      found.push(format!(
         "schema is {}, not {}",
         shown(data.get("schema")),
         repr_text(SCHEMA)
      ));
   }

   let Some(animations) = data.list("anims") else {
      found.push("'anims' is not a list".to_string());
      return found;
   };
   let mut seen: Vec<String> = Vec::new();

   for (at, animation) in animations.iter().enumerate() {
      let name = animation.get("name").unwrap_or(&Json::Null);

      match name.as_text() {
         Some(text) if is_identifier(text) => {
            if seen.iter().any(|known| known == text) {
               found.push(format!("animation {at}: name {} is used twice", repr_text(text)));
            }
         }
         _ => found.push(format!(
            "animation {at}: name {} is not an identifier",
            repr(name)
         )),
      }

      let name = crate::json::plain(name);
      seen.push(name.clone());
      let Some(commands) = animation.list("cmds").filter(|commands| !commands.is_empty()) else {
         found.push(format!("{name}: no commands"));
         continue;
      };

      for (at, entry) in commands.iter().enumerate() {
         if let Err(problem) = EngineCommand::of(entry, numbers) {
            found.push(format!("{name} command {at}: {problem}"));
         } else if entry.text("op") == Some(JUMP)
            && number(entry, "target").is_ok_and(|target| target >= commands.len() as i64)
         {
            let target = crate::json::plain(entry.get("target").unwrap_or(&Json::Null));
            found.push(format!(
               "{name} command {at}: jump to {target}, past the last command"
            ));
         }
      }

      let last = commands.last().and_then(|entry| entry.get("op"));

      if !last
         .and_then(Json::as_text)
         .is_some_and(|name| [END, JUMP].contains(&name))
      {
         found.push(format!(
            "{name}: the last command is {}: an animation ends with end or jump",
            shown(last)
         ));
      }
   }

   found
}

/// Writes a text when the file does not hold it already. Tells whether it wrote.
pub fn write_if_changed(path: &Path, text: &str) -> Outcome<bool> {
   let text = text.replace("\r\n", "\n");

   if std::fs::read(path).is_ok_and(|found| found == text.as_bytes()) {
      return Ok(false);
   }

   let written = path
      .parent()
      .map_or(Ok(()), std::fs::create_dir_all)
      .and_then(|()| std::fs::write(path, text));
   written.map_err(|e| StudioError::new(system_message(&e, path)))?;
   Ok(true)
}

/// The C++ name of an animation, or of its table.
pub fn cpp_name(name: &str, is_table: bool) -> String {
   let camel: String = name
      .split('_')
      .filter_map(|part| {
         let mut letters = part.chars();
         Some(letters.next()?.to_uppercase().collect::<String>() + letters.as_str())
      })
      .collect();
   format!("k{camel}Affine{}", if is_table { "Table" } else { "" })
}

fn cpp_command(entry: &Json) -> String {
   let read = |key: &str| number(entry, key).unwrap_or_default();

   match entry.text("op").unwrap_or_default() {
      FRAME => format!(
         "af::frame({}, {}, {}, {})",
         read("x_scale"),
         read("y_scale"),
         read("rotation"),
         read("duration")
      ),
      LOOP => format!("af::loop({})", read("count")),
      JUMP => format!("af::jump({})", read("target")),
      _ => "af::end()".to_string(),
   }
}

/// The file as a C++ header. The source's name is said in its first line.
pub fn export_cpp(data: &Json, numbers: &EngineNumbers, source: &str) -> Outcome<String> {
   const LINE_LENGTH: usize = 120;
   const CLOSING: &str = "};";
   let found = problems(data, numbers);

   if !found.is_empty() {
      refuse!("{}", found.join("; "));
   }

   let from = if source.is_empty() {
      String::new()
   } else {
      format!(" from {source}")
   };
   let mut lines = vec![
      format!("// Generated by the Studio's affine animation editor{from}: do not edit."),
      "// Include it where `namespace af = capsule::screen::affine;` is in scope.".to_string(),
      "#pragma once".to_string(),
      String::new(),
   ];

   for animation in data.entries("anims") {
      let name = animation.text("name").unwrap_or_default();
      let commands = animation.entries("cmds");
      let head = format!("inline constexpr af::Cmd {}[] = {{", cpp_name(name, false));
      let texts: Vec<String> = commands.iter().map(cpp_command).collect();
      let body = texts.join(", ");
      lines.push(format!(
         "/// Affine animation {name} ({} commands).",
         commands.len()
      ));

      if head.len() + body.len() + CLOSING.len() <= LINE_LENGTH {
         lines.push(head + &body + CLOSING);
      } else {
         lines.push(head);
         lines.extend(texts.iter().map(|text| format!("   {text},")));
         lines.push(CLOSING.to_string());
      }

      lines.push("/// Its table (a sprite template's affine animations).".to_string());
      lines.push(format!(
         "inline constexpr const af::Cmd* {}[] = {{{}}};",
         cpp_name(name, true),
         cpp_name(name, false)
      ));
      lines.push(String::new());
   }

   Ok(lines.join("\n"))
}

/// The animation after one step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
   /// The step, from 1.
   pub step: usize,
   /// The command.
   pub command: i64,
   /// Steps the command still takes.
   pub delay: i64,
   /// Repeats left.
   pub repeats: i64,
   /// The width, in the engine's scale numbers.
   pub x_scale: i64,
   /// The height.
   pub y_scale: i64,
   /// The angle.
   pub rotation: i64,
   /// What the hardware gets.
   pub matrix: Matrix,
   /// Whether the animation ended.
   pub ended: bool,
   /// What stopped the simulation, or nothing.
   pub problem: String,
}

struct Simulator<'a> {
   numbers: &'a EngineNumbers,
   commands: Vec<EngineCommand>,
   now: Step,
   starting: bool,
   has_matrix: bool,
}

/// Runs an animation for some steps.
pub fn simulate(commands: &[Json], steps: usize, numbers: &EngineNumbers) -> Outcome<Vec<Step>> {
   let commands: Vec<EngineCommand> = commands
      .iter()
      .map(|entry| EngineCommand::of(entry, numbers))
      .collect::<Outcome<_>>()?;

   if commands.is_empty() {
      refuse!("the animation has no commands");
   }

   let mut simulator = Simulator {
      numbers,
      commands,
      now: Step {
         x_scale: numbers.scale_one,
         y_scale: numbers.scale_one,
         ..Step::default()
      },
      starting: true,
      has_matrix: false,
   };
   Ok((1..=steps).map(|number| simulator.step(number)).collect())
}

impl Simulator<'_> {
   fn at(&self, index: i64) -> Outcome<EngineCommand> {
      let index = index & BYTE_MAX;

      match self.commands.get(index as usize) {
         Some(command) => Ok(*command),
         None => refuse!(
            "command {index} is past the animation's {} commands",
            self.commands.len()
         ),
      }
   }

   fn current_matrix(&self) -> Matrix {
      Matrix::of(
         self.numbers,
         self.now.x_scale,
         self.now.y_scale,
         self.now.rotation,
      )
   }

   fn update(&mut self, command: EngineCommand) {
      let now = &mut self.now;
      now.x_scale = s16(now.x_scale + command.a);
      now.y_scale = s16(now.y_scale + command.b);
      now.rotation = (now.rotation + (command.c << ROTATION_SHIFT)) & (WORD_VALUES - 1) & !BYTE_MAX;
      self.now.matrix = self.current_matrix();
      self.has_matrix = true;
   }

   /// Starts a frame command: one with a duration changes the values over it, one without sets them.
   fn apply(&mut self, command: EngineCommand) {
      if command.d != 0 {
         self.update(command);
         self.now.delay = command.d - 1;
         return;
      }

      self.now.x_scale = s16(command.a);
      self.now.y_scale = s16(command.b);
      self.now.rotation = (command.c << ROTATION_SHIFT) & (WORD_VALUES - 1);
      self.update(EngineCommand::default());
      self.now.delay = 0;
   }

   fn begin(&mut self) -> Outcome<()> {
      let first = self.at(0)?;

      if first.a == self.numbers.type_end {
         return Ok(());
      }

      self.starting = false;
      self.now.command = 0;
      self.now.delay = 0;
      self.now.repeats = 0;
      self.now.ended = false;
      self.apply(first);
      Ok(())
   }

   fn walk_to_loop_top(&mut self) -> Outcome<()> {
      if self.now.repeats == 0 {
         return Ok(());
      }

      let before = |command: i64| (command - 1) & BYTE_MAX;
      self.now.command = before(self.now.command);

      while self.now.command != 0 && self.at(self.now.command - 1)?.a != self.numbers.type_loop {
         self.now.command = before(self.now.command);
      }

      self.now.command = before(self.now.command);
      Ok(())
   }

   fn go_on(&mut self) -> Outcome<()> {
      for _ in 0..MAX_CHAIN {
         if self.now.delay != 0 {
            self.now.delay -= 1;
            let command = self.at(self.now.command)?;
            self.update(command);
            return Ok(());
         }

         self.now.command = (self.now.command + 1) & BYTE_MAX;
         let command = self.at(self.now.command)?;

         if command.a == self.numbers.type_loop {
            self.now.repeats = match self.now.repeats {
               0 => command.b & BYTE_MAX,
               left => left - 1,
            };
            self.walk_to_loop_top()?;
            continue;
         }

         if command.a == self.numbers.type_jump {
            self.now.command = command.b & BYTE_MAX;
            let target = self.at(self.now.command)?;
            self.apply(target);
         } else if command.a == self.numbers.type_end {
            self.now.ended = true;
            self.now.command = (self.now.command - 1) & BYTE_MAX;
            self.update(EngineCommand::default());
         } else {
            self.apply(command);
         }

         return Ok(());
      }

      refuse!("the loop never reaches a frame (the engine would not return from this step)")
   }

   fn step(&mut self, number: usize) -> Step {
      if self.now.problem.is_empty() {
         let done = if self.starting { self.begin() } else { self.go_on() };

         if let Err(problem) = done {
            self.now.problem = problem.message().to_string();
         }
      }

      let matrix = if self.has_matrix {
         self.now.matrix
      } else {
         self.current_matrix()
      };
      Step {
         step: number,
         matrix,
         ..self.now.clone()
      }
   }
}

/// The shapes an animation is shown with, and their sides in pixels.
pub const SHAPES: [(&str, usize); 2] = [("ball", 32), ("box", 16)];

const BODY: [u8; 3] = [224, 64, 48];
const RING: [u8; 3] = [112, 32, 24];

fn shape_side(shape: &str) -> usize {
   const LARGEST: usize = 32;
   SHAPES
      .iter()
      .find(|(name, _)| *name == shape)
      .map_or(LARGEST, |(_, side)| *side)
}

fn shape_pixel(shape: &str, x: i64, y: i64) -> Option<[u8; 3]> {
   const BALL_RADIUS: i64 = 15;
   const RING_RADIUS: i64 = 9;
   const MARKER_ROWS: i64 = 6;
   const MARKER_HALF_WIDTH: i64 = 3;
   const MARKER: [u8; 3] = [255, 255, 255];
   const EDGE: [u8; 3] = [248, 248, 0];
   let side = shape_side(shape) as i64;
   let half = side / 2;

   if shape == "box" {
      let is_edge = [x, y].iter().any(|&at| at == 0 || at == side - 1);
      return Some(match (is_edge, x < half) {
         (true, _) => EDGE,
         (false, true) => BODY,
         (false, false) => RING,
      });
   }

   let (dx, dy) = (x - half, y - half);
   let square = dx * dx + dy * dy;

   if square >= BALL_RADIUS * BALL_RADIUS {
      None
   } else if y <= MARKER_ROWS && dx.abs() <= MARKER_HALF_WIDTH {
      Some(MARKER)
   } else if square > RING_RADIUS * RING_RADIUS {
      Some(RING)
   } else {
      Some(BODY)
   }
}

/// A shape turned and scaled as the hardware does it. A double-size sprite has room around it.
pub fn render_sprite(matrix: &Matrix, shape: &str, is_double: bool) -> PixelImage {
   const FRACTION_BITS: i64 = 8;
   let side = shape_side(shape) as i64;
   let whole = if is_double { side * 2 } else { side };
   let (center, half) = (whole / 2, side / 2);
   let mut picture = PixelImage::new(whole as usize, whole as usize);

   for y in 0..whole {
      for x in 0..whole {
         let (dx, dy) = (x - center, y - center);
         let from_x = ((matrix.pa * dx + matrix.pb * dy) >> FRACTION_BITS) + half;
         let from_y = ((matrix.pc * dx + matrix.pd * dy) >> FRACTION_BITS) + half;
         let is_inside = (0..side).contains(&from_x) && (0..side).contains(&from_y);

         if let Some(color) = is_inside.then(|| shape_pixel(shape, from_x, from_y)).flatten() {
            picture.set(x as usize, y as usize, color);
         }
      }
   }

   picture
}
