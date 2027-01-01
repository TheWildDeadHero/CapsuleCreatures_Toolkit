//! The engine's steps that aliases are made of, the operands of commands, and references into a machine's memory.

use super::manifest::{Command, Manifest};
use crate::error::Outcome;
use crate::json::{Json, plain, repr, repr_text};
use crate::refuse;

/// An operand type.
pub struct OperandType {
   name: &'static str,
   /// Bytes it takes in the code (0: a list of any length).
   pub bytes: i64,
   /// The letter it has in the signature of an animation command.
   pub letter: char,
   /// What a step reads it as; nothing when no step can.
   read_as: Option<ReadAs>,
}

/// What a step reads an operand as.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadAs {
   Number,
   Code,
   Reference,
}

const fn operand(name: &'static str, bytes: i64, letter: char, read_as: Option<ReadAs>) -> OperandType {
   OperandType {
      name,
      bytes,
      letter,
      read_as,
   }
}

/// Every operand type.
const OPERAND_TYPES: [OperandType; 15] = [
   operand("u8", 1, 'b', Some(ReadAs::Number)),
   operand("s8", 1, 'c', Some(ReadAs::Number)),
   operand("u16", 2, 'h', Some(ReadAs::Number)),
   operand("s16", 2, 's', Some(ReadAs::Number)),
   operand("u32", 4, 'w', Some(ReadAs::Number)),
   operand("code", 4, 'a', Some(ReadAs::Code)),
   operand("ref", 4, 'w', Some(ReadAs::Reference)),
   operand("battler", 1, 'b', Some(ReadAs::Number)),
   operand("string", 2, 'h', Some(ReadAs::Number)),
   operand("template", 2, 'T', None),
   operand("task", 2, 'K', None),
   operand("sound_task", 2, 'S', None),
   operand("callback", 2, 'C', None),
   operand("data", 2, 'D', None),
   operand(ANY_LENGTH, 0, 'v', None),
];

/// The operand type of a list of any length.
pub const ANY_LENGTH: &str = "args";

/// The mode a step takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
   /// How it changes a value.
   Change,
   /// What two runs of bytes have to be.
   Match,
}

struct Step {
   name: &'static str,
   parameters: &'static [&'static str],
   has_width: bool,
   mode: Option<Mode>,
   /// Whether the animation player runs it too; the battle machine runs every one.
   is_for_animations: bool,
}

const fn step(name: &'static str, parameters: &'static [&'static str], is_for_animations: bool) -> Step {
   Step {
      name,
      parameters,
      has_width: false,
      mode: None,
      is_for_animations,
   }
}

/// Every step.
const STEPS: [Step; 14] = [
   step("nop", &[], true),
   step("jump", &["target"], true),
   Step {
      has_width: true,
      ..step("jump_if", &["compare", "ref", "value", "target"], true)
   },
   Step {
      mode: Some(Mode::Match),
      ..step("jump_if_bytes", &["a", "b", "size", "target"], true)
   },
   step("call", &["target"], false),
   step("return", &[], false),
   step("end", &[], false),
   step("yield", &[], true),
   step("pause", &["frames"], false),
   step("pause_if_set", &["flag", "frames"], false),
   Step {
      has_width: true,
      ..step("wait_until", &["compare", "ref", "value"], true)
   },
   step("hold", &[], true),
   Step {
      has_width: true,
      mode: Some(Mode::Change),
      ..step("modify", &["ref", "value"], true)
   },
   step("copy", &["dest", "src", "size"], true),
];

/// Parameters that take a reference.
const REFERENCE_PARAMETERS: [&str; 6] = ["ref", "flag", "a", "b", "dest", "src"];

/// The parameter that takes a place in the code.
const CODE_PARAMETER: &str = "target";

/// The parameter that takes a comparison.
const COMPARE_PARAMETER: &str = "compare";

/// Names of the comparisons.
const COMPARISONS: [&str; 6] = [
   "equal",
   "not_equal",
   "greater",
   "less",
   "common_bits",
   "no_common_bits",
];

/// Names of the ways to change a value.
const CHANGES: [&str; 5] = ["set", "add", "sub", "or", "bic"];

/// Names of what two runs of bytes have to be.
const MATCHES: [&str; 2] = ["equal", "not_equal"];

/// Bytes a changed value may have.
const WIDTHS: [i64; 3] = [1, 2, 4];

/// The kinds of references, by number.
const REFERENCE_KINDS: [&str; 4] = ["code", "variable", "table", "value"];

/// First bit of a reference's kind.
const KIND_SHIFT: u32 = 28;

/// The largest number of a variable or table.
const MAX_REFERENCE_ID: i64 = 0xFFF;

/// The largest offset in bytes.
const MAX_REFERENCE_OFFSET: i64 = 0xFFFF;

/// The virtual machine that runs every step.
const BATTLE_MACHINE: &str = "battle";

/// The virtual machine that runs some of them.
pub const ANIMATION_PLAYER: &str = "anim";

/// The operand type with a name.
pub fn operand_type(name: &str) -> Option<&'static OperandType> {
   OPERAND_TYPES.iter().find(|operand| operand.name == name)
}

/// Checks a reference given as a number or as an object with its kind, number and offset.
pub fn check_reference(value: &Json) -> Outcome<()> {
   let number = |key: &str| value.get(key).map_or(Ok(0), |given| whole(given, key));
   let (id, offset) = (number("id")?, number("offset")?);
   let holds_payload = match value.get("kind") {
      None => false,
      Some(Json::Text(kind)) if REFERENCE_KINDS.contains(&kind.as_str()) => {
         matches!(kind.as_str(), "code" | "value")
      }
      Some(kind) => match kind.as_integer() {
         Some(kind) => kind == 0 || kind == 3,
         None => refuse!("unknown reference kind {}", repr(kind)),
      },
   };

   if holds_payload {
      if !(0..1 << KIND_SHIFT).contains(&id) {
         refuse!("reference payload {id} out of range");
      }
   } else if !(0..=MAX_REFERENCE_ID).contains(&id) || !(0..=MAX_REFERENCE_OFFSET).contains(&offset) {
      refuse!("reference id {id} or offset {offset} out of range");
   }

   Ok(())
}

fn whole(value: &Json, at: &str) -> Outcome<i64> {
   match value.as_integer() {
      Some(number) => Ok(number),
      None => refuse!("{at}: {} is not a whole number", repr(value)),
   }
}

/// Checks the steps of an alias, or those that could replace a native.
pub fn check_steps(command: &Command, manifest: &Manifest) -> Outcome<()> {
   let at = format!("{}: op {}", manifest.file_name(), command.name);

   for given in &command.steps {
      let name = given.text("op").unwrap_or_default();
      let Some(step) = STEPS.iter().find(|step| step.name == name) else {
         let shown = given.get("op").unwrap_or(&Json::Null);
         refuse!("{at}: unknown step {}", repr(shown));
      };
      let is_run = match manifest.machine.as_str() {
         BATTLE_MACHINE => true,
         ANIMATION_PLAYER => step.is_for_animations,
         _ => false,
      };

      if !is_run {
         refuse!(
            "{at}: the {} VM does not run step {}",
            manifest.machine,
            repr_text(name)
         );
      }

      check_arguments(command, manifest, step, given, &at)?;

      let mode_is = |key: &str, known: &[&str]| given.text(key).is_some_and(|word| known.contains(&word));
      let width = given.get("width").map_or(Some(1), Json::as_integer);

      if step.has_width && !width.is_some_and(|width| WIDTHS.contains(&width)) {
         refuse!("{at}: step {name}: width must be one of (1, 2, 4)");
      }

      if step.mode == Some(Mode::Change) && !mode_is("alu", &CHANGES) {
         refuse!("{at}: step {name}: alu must be one of {}", CHANGES.join(", "));
      }

      if step.mode == Some(Mode::Match) && !mode_is("when", &MATCHES) {
         refuse!("{at}: step {name}: when must be one of {}", MATCHES.join(", "));
      }
   }

   Ok(())
}

fn check_arguments(
   command: &Command,
   manifest: &Manifest,
   step: &Step,
   given: &Json,
   at: &str,
) -> Outcome<()> {
   let nothing = Json::object([]);
   let arguments = given.get("args").unwrap_or(&nothing);
   let names = arguments
      .as_object()
      .into_iter()
      .flat_map(|entries| entries.keys());

   for name in names {
      if !step.parameters.contains(&name.as_str()) {
         refuse!("{at}: step {} has no parameter {}", step.name, repr_text(name));
      }
   }

   for parameter in step.parameters {
      let Some(value) = arguments.get(parameter) else {
         refuse!("{at}: step {} needs {}", step.name, repr_text(parameter));
      };
      check_argument(command, manifest, parameter, value, &format!("{at}: {parameter}"))?;
   }

   Ok(())
}

fn check_argument(
   command: &Command,
   manifest: &Manifest,
   parameter: &str,
   value: &Json,
   at: &str,
) -> Outcome<()> {
   let takes_reference = REFERENCE_PARAMETERS.contains(&parameter);
   let takes_code = parameter == CODE_PARAMETER;

   if let Some(name) = value.as_text() {
      let shown = repr_text(name);
      let Some(operand) = command.operands.iter().find(|operand| operand.name == name) else {
         refuse!("{at}: no operand named {shown}");
      };
      let Some(read_as) = operand.kind.read_as.filter(|_| operand.has_place) else {
         refuse!(
            "{at}: operand {shown} ({}) cannot be a step argument",
            operand.kind.name
         );
      };

      if takes_reference && read_as != ReadAs::Reference {
         refuse!("{at}: operand {shown} must be a ref");
      }

      if takes_code && read_as != ReadAs::Code {
         refuse!("{at}: operand {shown} must be code");
      }

      return Ok(());
   }

   if let Some(reference) = value.get("ref") {
      return match reference.as_text() {
         Some(name) if manifest.references.contains(name) => Ok(()),
         Some(name) => refuse!("{at}: no ref named {} in the manifest's refs", repr_text(name)),
         None => check_reference(reference),
      };
   }

   if let Some(constant) = value.get("const") {
      let compares =
         parameter == COMPARE_PARAMETER && constant.as_text().is_some_and(|word| COMPARISONS.contains(&word));
      let number = constant.as_integer().or(constant.as_bool().map(i64::from));

      if !compares && !number.is_some_and(|number| (0..=i64::from(u32::MAX)).contains(&number)) {
         refuse!("{at}: constant {} out of range", repr(constant));
      }

      if takes_reference || takes_code {
         refuse!("{at}: a constant {parameter} must be given as a ref");
      }

      return Ok(());
   }

   refuse!(
      "{at}: {} is neither an operand name, a const nor a ref",
      repr(value)
   );
}

/// A step as a line, such as "jump_if width 1: compare=cmp, target=target".
pub fn step_line(step: &Json) -> String {
   let mut line = plain(step.get("op").unwrap_or(&Json::Null));

   for key in ["width", "alu", "when"] {
      if let Some(value) = step.get(key) {
         line += &format!(" {key} {}", plain(value));
      }
   }

   let arguments = step.get("args").and_then(Json::as_object);
   let shown: Vec<String> = arguments
      .into_iter()
      .flatten()
      .map(|(name, value)| match value {
         Json::Text(text) => format!("{name}={text}"),
         other => format!("{name}={}", crate::json::format_flat(other)),
      })
      .collect();
   format!("{line}: {}", shown.join(", "))
}
