//! Compiles the whole program: the declarations, every script, the maps' triggers and how the state is stored.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use super::call_graph::Reached;
use super::operands::{Read, reads_of};
use super::{Compiler, Script};
use crate::compilers::field_placeholders::BindingKind;
use crate::compilers::manifests::asset_key;
use crate::compilers::script::bank::{Bank, BankMap, BankPlaceholder, BankTrigger, CodeSpan, StoredVariable};
use crate::compilers::script::declarations::number_of;
use crate::compilers::script::diagnostics::{Place, ScriptError};
use crate::compilers::script::emitter::Emitter;
use crate::compilers::script::implicit::{self, ACTION_ANSWER, ACTION_MEMBER, DARKNESS, ESCAPE};
use crate::compilers::script::implicit::{CALL_CONTACT, CALL_METHOD, EGG_MEMBER, STEP_MEMBER, STEP_OUTCOME};
use crate::compilers::script::language::{CONDITION_KINDS, FRAME_TRIGGER};
use crate::compilers::script::parser::{ParsedSource, parse_source};
use crate::compilers::script::tree::{Statement, Trigger};
use crate::error::Outcome;
use crate::json::repr_text;

/// Most flags or variables: a trigger tells them apart by the bit above.
const MAX_STATE: usize = 0x8000;

/// The bit of a variable a trigger reads.
const VARIABLE_BIT: i64 = 0x8000;

/// Most bytes of a script.
const MAX_SCRIPT_BYTES: usize = 0xFFFF;

/// The condition of a trigger without one.
const NO_CONDITION: usize = 0xFFFF;

/// Most triggers of a map.
const MAX_MAP_TRIGGERS: usize = 255;

/// Most scripts, triggers or read values of a bank.
const MAX_ENTRIES: usize = 0xFFFF;

/// Most bytes of the flags or variables of a lifetime.
const MAX_STATE_BYTES: i64 = 0xFFFF;

/// Most bytes of the names the game fills in.
const MAX_NAME_BYTES: i64 = 0xFFFF;

/// What a script's code starts at a multiple of.
const CODE_ALIGNMENT: usize = 2;

/// Flags of a byte.
const BITS: usize = 8;

/// The bytes before a name the game fills in: its length.
const LENGTH_BYTES: i64 = 1;

/// The scripts as they are compiled, before they are laid out.
#[derive(Default)]
struct Compiled {
   codes: Vec<(String, Vec<u8>)>,
   waiting: HashSet<String>,
   uses_self: HashSet<String>,
}

/// The triggers of every map.
#[derive(Default)]
struct Triggers {
   maps: Vec<BankMap>,
   triggers: Vec<BankTrigger>,
   reads: Vec<i64>,
   conditions: Vec<(String, Vec<u8>)>,
}

impl Compiler<'_> {
   /// Compiles everything. Fails only where a declaration the battle or the world adds cannot be read.
   pub(super) fn run(&mut self, folder: &Path, texts: &HashMap<String, String>) -> Outcome<Bank> {
      let mut sources = self.parse_all(folder, texts);
      self.add_implicit(&mut sources)?;

      for source in sources {
         self.declare(source.declarations);
      }

      let first_flags = self.number_flags();
      let (flag_count, variable_count) = (self.flag_ids.len(), self.declarations.variables.len());

      if flag_count > MAX_STATE || variable_count > MAX_STATE {
         self.manifest_error("too many flags or variables (32,768 of each at most)");
      }

      let (placeholders, name_bytes) = self.placeholders()?;
      let compiled = self.compile_scripts();
      let triggers = self.triggers(&compiled);
      self.report_unused();
      let mut bank = self.stored(&first_flags);
      self.lay_out(&mut bank, compiled, triggers);

      bank.first_flags = first_flags;
      bank.stack_depth = self.inputs.settings.stack_depth;
      bank.natives = self.declarations.natives.keys().cloned().collect();
      bank.placeholders = placeholders;
      bank.placeholder_names = self.inputs.field.bindings.keys().cloned().collect();
      bank.name_bytes = name_bytes;
      self.add_records(&mut bank);
      bank.text = std::mem::take(&mut self.texts.codes);
      Ok(bank)
   }

   /// Adds the declarations the battle and the world make; what uses them is no script, so they count as used.
   fn add_implicit(&mut self, sources: &mut Vec<ParsedSource>) -> Outcome<()> {
      let inputs = self.inputs;
      let language = self.language;
      let nothing = Default::default();
      let battle = inputs.battle.as_ref().unwrap_or(&nothing);
      let world = self.around.world.as_ref();
      let mut add = |text: String, file: &str| -> Outcome<()> {
         sources.push(parse_source(&text, file, language).map_err(ScriptError::into_studio)?);
         Ok(())
      };

      if !battle.field_effects.is_empty() {
         let file = inputs.battle_file("field_effects");
         add(implicit::effect_source(&battle.field_effects), &file)?;

         for effect in &battle.field_effects {
            self.uses_variable(implicit::effect_variable(&effect.name));
         }
      }

      let is_dark =
         world.is_some_and(|world| world.is_dark) || sources.iter().any(|source| source.sets_darkness);
      let has_places = world.is_some_and(|world| !world.flight_points.is_empty() || world.has_escape);
      let mut add = |text: String, file: &str| -> Outcome<()> {
         sources.push(parse_source(&text, file, language).map_err(ScriptError::into_studio)?);
         Ok(())
      };

      if !battle.field_actions.is_empty() || has_places || is_dark {
         add(
            implicit::action_source(battle, world, is_dark),
            &inputs.action_file,
         )?;

         for name in [ACTION_MEMBER, ACTION_ANSWER, DARKNESS].into_iter().chain(ESCAPE) {
            self.uses_variable(name);
         }

         for point in world.iter().flat_map(|world| &world.flight_points) {
            self.uses_flag(implicit::flight_flag(&point.name));
         }
      }

      self.used.extend(battle.references());

      if !battle.step_effects.is_empty() {
         let file = inputs.battle_file("step_effects");
         add(implicit::step_source(&battle.step_effects), &file)?;

         for effect in &battle.step_effects {
            self.uses_variable(implicit::step_variable(&effect.name));
         }

         self.uses_variable(STEP_MEMBER);
         self.uses_variable(STEP_OUTCOME);
      }

      // The engine's compiler names these files by what stands before the first colon.
      let battle_name = inputs.battle_name.split(':').next().unwrap_or_default();

      if battle.eggs.has_eggs {
         add(implicit::egg_source(), &format!("{battle_name}: eggs"))?;
         self.uses_variable(EGG_MEMBER);
      }

      if !battle.calls.lists.is_empty() {
         add(implicit::call_source(), &format!("{battle_name}: calls"))?;
         self.uses_variable(CALL_METHOD);
         self.uses_variable(CALL_CONTACT);
      }

      if let Some(world) = world {
         self.used.extend(world.override_states.iter().cloned());
      }

      Ok(())
   }

   /// Numbers the flags lifetime by lifetime. Gives the first of each lifetime, then how many there are.
   fn number_flags(&mut self) -> Vec<usize> {
      let mut first = Vec::new();

      for lifetime in self.language.lifetimes() {
         first.push(self.flag_ids.len());

         for (name, flag) in &self.declarations.flags {
            if flag.value == *lifetime {
               self.flag_ids.insert(name.clone(), self.flag_ids.len() as i64);
            }
         }
      }

      first.push(self.flag_ids.len());
      first
   }

   /// The placeholders, and the bytes of the names the game fills in.
   fn placeholders(&mut self) -> Outcome<(Vec<BankPlaceholder>, i64)> {
      let field = &self.inputs.field;
      let mut found = Vec::new();
      let mut name_bytes = 0;

      for (name, binding) in &field.bindings {
         let at = format!("placeholder {{{name}}}");
         let mut placeholder = BankPlaceholder {
            kind: binding.kind as usize,
            ..BankPlaceholder::default()
         };

         match binding.kind {
            BindingKind::Name => {
               let room = binding.value.as_integer().unwrap_or(0);
               placeholder.parameter = room;
               placeholder.text = name_bytes as usize;
               name_bytes += LENGTH_BYTES + room;
            }
            BindingKind::Variable => {
               let variable = binding.value.as_text().unwrap_or_default();

               match number_of(&self.declarations.variables, variable) {
                  Some(number) => {
                     self.uses_variable(variable);
                     placeholder.index = number;
                  }
                  None => {
                     self.manifest_error(format!("{at}: unknown variable {}", repr_text(variable)));
                  }
               }
            }
            BindingKind::Term => {
               let codes = field.term_codes(&at, &binding.value, &binding.form())?;
               placeholder.text = self.texts.add(codes);
            }
            BindingKind::Record => {
               let role = binding.value.as_text().unwrap_or_default();
               let slot = binding.extra.get("slot").and_then(|slot| slot.as_integer());
               placeholder.parameter = slot.unwrap_or(0);
               placeholder.index = field.records.roles.get(role).map_or(0, |role| i64::from(role.id));
               placeholder.text = field.text_codes(role);
            }
         }

         found.push(placeholder);
      }

      if name_bytes > MAX_NAME_BYTES {
         self.manifest_error("the name slots take more than 64 KB");
      }

      Ok((found, name_bytes))
   }

   fn compile_scripts(&mut self) -> Compiled {
      let mut compiled = Compiled::default();
      let mut calls = Reached::new();
      let scripts: Vec<_> = self
         .declarations
         .scripts
         .iter()
         .map(|(name, script)| (name.clone(), script.clone()))
         .collect();

      for (name, declared) in scripts {
         let (code, script) = self.compile_script(&name, &declared.value, &declared.place);

         if script.waits {
            compiled.waiting.insert(name.clone());
         }

         if self.uses_self {
            compiled.uses_self.insert(name.clone());
         }

         compiled.codes.push((name.clone(), code));
         calls.insert(name.clone(), script.calls);
         self.jumps.insert(name, script.follows);
      }

      self.check_calls(&calls);
      self.inherit(&calls, &mut compiled.waiting);
      self.inherit(&calls, &mut compiled.uses_self);
      compiled
   }

   /// Gives scripts what the scripts they reach have.
   fn inherit(&self, calls: &Reached, having: &mut HashSet<String>) {
      loop {
         let gained: Vec<String> = self
            .declarations
            .scripts
            .keys()
            .filter(|&name| !having.contains(name))
            .filter(|&name| {
               let reached = [calls.get(name), self.jumps.get(name)]
                  .into_iter()
                  .flatten()
                  .flatten();
               reached.into_iter().any(|next| having.contains(next))
            })
            .cloned()
            .collect();

         if gained.is_empty() {
            break;
         }

         having.extend(gained);
      }
   }

   fn compile_script(&mut self, name: &str, body: &[Statement], place: &Place) -> (Vec<u8>, Script) {
      let language = self.language;
      let mut out = Emitter::new(language);
      let mut script = Script::default();
      self.uses_self = false;

      if self.statements(&mut out, body, &mut script) {
         out.op("End");
      }

      for branch in std::mem::take(&mut out.branches) {
         if let Some(&target) = out.labels.get(&branch.label) {
            out.patch(branch.at, target);
            continue;
         }

         match self.declarations.scripts.get_index_of(&branch.label) {
            // The script goes on in the other one, which takes its place on the stack.
            Some(number) if branch.is_goto => {
               out.replace_op(branch.at - 1, "Jump");
               out.patch(branch.at, number);
               script.follows.insert(branch.label);
            }
            _ => {
               let label = repr_text(&branch.label);
               self.error(&branch.place, format!("unknown label {label}"));
            }
         }
      }

      if out.code.len() > MAX_SCRIPT_BYTES {
         let length = out.code.len();
         self.error(
            place,
            format!("script {name} is {length} bytes; the limit is 65,535"),
         );
      }

      (out.code, script)
   }

   fn triggers(&mut self, compiled: &Compiled) -> Triggers {
      let mut found = Triggers::default();
      let maps: Vec<_> = self
         .declarations
         .maps
         .iter()
         .map(|(name, map)| (name.clone(), map.clone()))
         .collect();
      let most_frame = self.constant("kMaxTriggers");

      for (name, map) in maps {
         let first = found.triggers.len();
         let mut counts = [0; CONDITION_KINDS.len()];

         for trigger in &map.value {
            self.trigger(&name, trigger, compiled, &mut counts, &mut found);
         }

         let count = found.triggers.len() - first;

         if counts[0] > most_frame {
            self.error(
               &map.place,
               format!(
                  "map {name} has {} on_frame triggers; at most {most_frame}",
                  counts[0]
               ),
            );
         }

         if count > MAX_MAP_TRIGGERS {
            self.error(
               &map.place,
               format!("map {name} has {count} entries; at most {MAX_MAP_TRIGGERS}"),
            );
         }

         let key = asset_key("map", &name, "map").unwrap_or(0);
         found.maps.push(BankMap {
            key,
            first,
            count,
            name,
         });
      }

      if found.triggers.len() > MAX_ENTRIES || found.reads.len() > MAX_ENTRIES {
         self.manifest_error("too many map triggers or trigger dependencies in the bank (65,535 at most)");
      }

      found.maps.sort_by_key(|map| map.key);
      found
   }

   /// Compiles a trigger. The counts are how many triggers the map has of each kind with a condition.
   fn trigger(
      &mut self,
      map: &str,
      trigger: &Trigger,
      compiled: &Compiled,
      counts: &mut [i64; CONDITION_KINDS.len()],
      found: &mut Triggers,
   ) {
      let place = &trigger.place;
      let kind = trigger.kind.text.as_str();
      let target = &trigger.script;
      let (script, is_known) = self.script(target, place);

      if !is_known {
         return;
      }

      if kind != FRAME_TRIGGER && compiled.waiting.contains(target) {
         self.error(
            place,
            format!(
               "{kind} script {target} waits (messages, menus, delays or waiting natives); it must run to its end \
                at once"
            ),
         );
      }

      let first_read = found.reads.len();
      let mut condition = NO_CONDITION;

      if let (Some(at), Some(asked)) = (
         CONDITION_KINDS.iter().position(|known| *known == kind),
         &trigger.condition,
      ) {
         counts[at] += 1;
         let language = self.language;
         let mut out = Emitter::new(language);
         let otherwise = out.new_label();
         self.jump(&mut out, asked, &otherwise, false);
         out.op("TriggerTrue");
         out.place(&otherwise);
         out.op("End");

         for branch in std::mem::take(&mut out.branches) {
            out.patch(branch.at, out.labels[&branch.label]);
         }

         condition = self.declarations.scripts.len() + found.conditions.len();
         found
            .conditions
            .push((format!("{map}.{kind}.{}", counts[at]), out.code));
         let mut reads = BTreeSet::new();
         reads_of(asked, &mut reads);
         self.add_reads(reads, kind, place, &mut found.reads);
      }

      found.triggers.push(BankTrigger {
         script,
         condition,
         first_read,
         reads: found.reads.len() - first_read,
         kind: trigger.kind.index,
      });
   }

   /// Adds the flags and variables a condition reads.
   fn add_reads(&mut self, asked: BTreeSet<Read>, kind: &str, place: &Place, reads: &mut Vec<i64>) {
      let first = reads.len();
      let mut dynamic = Vec::new();

      for read in asked {
         match read {
            Read::Dynamic(what) => dynamic.push(what),
            Read::Flag(name) => reads.extend(self.flag_ids.get(&name)),
            Read::Variable(name) => {
               let number = number_of(&self.declarations.variables, &name);
               reads.extend(number.map(|number| VARIABLE_BIT | number));
            }
         }
      }

      let is_frame = kind == FRAME_TRIGGER;

      if is_frame && !dynamic.is_empty() {
         self.error(
            place,
            format!(
               "on_frame conditions are re-checked only when flags and variables change, so they cannot read {}; \
                use a parallel object instead",
               dynamic.join(", ")
            ),
         );
      }

      let count = reads.len() - first;
      let most = self.constant("kMaxTriggerDeps");

      if count as i64 > most {
         self.error(
            place,
            format!("a trigger condition reads at most {most} flags and variables"),
         );
      }

      if count == 0 && is_frame {
         self.warn(
            place,
            "this condition reads no flag or variable: it is decided once, on entry",
         );
      }
   }

   fn report_unused(&mut self) {
      if !self.inputs.settings.warns_unused {
         return;
      }

      let flags = self.declarations.flags.iter();
      let flags = flags.map(|(name, flag)| ("flag", name.clone(), flag.place.clone()));
      let variables = self.declarations.variables.iter();
      let variables = variables.map(|(name, variable)| ("var", name.clone(), variable.place.clone()));
      let all: Vec<_> = flags.chain(variables).collect();

      for (kind, name, place) in all {
         if !self.used.contains(&(kind == "flag", name.clone())) {
            self.warn(&place, format!("{kind} {name} is never used"));
         }
      }
   }

   /// How flags and variables are stored: flags as bits, the widest variables first.
   fn stored(&mut self, first_flags: &[usize]) -> Bank {
      let language = self.language;
      let mut bank = Bank {
         flag_bytes: first_flags
            .windows(2)
            .map(|bounds| (bounds[1] - bounds[0]).div_ceil(BITS) as i64)
            .collect(),
         flag_names: self.flag_names(),
         variable_names: self.declarations.variables.keys().cloned().collect(),
         ..Bank::default()
      };
      let mut offsets: HashMap<&String, i64> = HashMap::new();
      let mut too_large = Vec::new();

      for (at, lifetime) in language.lifetimes().iter().enumerate() {
         let variables = self.declarations.variables.iter();
         let mut members: Vec<_> = variables
            .filter(|(_, variable)| variable.value.lifetime == *lifetime)
            .collect();
         members.sort_by_key(|(_, variable)| -variable.value.width);
         let mut offset: i64 = 0;

         for (name, variable) in members {
            let width = variable.value.width;
            offset = (offset + width - 1) / width * width;
            offsets.insert(name, offset);
            offset += width;
         }

         bank.variable_bytes.push(offset);

         if offset > MAX_STATE_BYTES || bank.flag_bytes[at] > MAX_STATE_BYTES {
            too_large.push(format!("the {lifetime} bank is larger than 64 KB"));
         }
      }

      let lifetimes = language.lifetimes();
      bank.variables = self
         .declarations
         .variables
         .iter()
         .map(|(name, variable)| {
            let variable = &variable.value;
            let lifetime = lifetimes.iter().position(|known| *known == variable.lifetime);
            StoredVariable {
               lowest: variable.lowest,
               highest: variable.highest,
               offset: offsets.get(name).copied().unwrap_or(0),
               lifetime: lifetime.unwrap_or(0),
               width: variable.width,
            }
         })
         .collect();

      for message in too_large {
         self.manifest_error(message);
      }

      bank
   }

   fn flag_names(&self) -> Vec<String> {
      let mut names: Vec<(&String, &i64)> = self.flag_ids.iter().collect();
      names.sort_unstable_by_key(|(_, number)| **number);
      names.into_iter().map(|(name, _)| name.clone()).collect()
   }

   /// Puts the code of the scripts and conditions together.
   fn lay_out(&mut self, bank: &mut Bank, compiled: Compiled, triggers: Triggers) {
      let mut starts: HashMap<Vec<u8>, usize> = HashMap::new();
      bank.script_count = compiled.codes.len();

      for (at, (name, code)) in compiled.codes.into_iter().chain(triggers.conditions).enumerate() {
         let length = code.len();
         let start = *starts.entry(code).or_insert_with_key(|code| {
            bank
               .code
               .resize(bank.code.len().next_multiple_of(CODE_ALIGNMENT), 0);
            let start = bank.code.len();
            bank.code.extend_from_slice(code);
            start
         });
         bank.scripts.push(CodeSpan {
            start,
            length,
            waits: at < bank.script_count && compiled.waiting.contains(&name),
         });
         bank.names.push(name);
      }

      if bank.scripts.len() > MAX_ENTRIES {
         self.manifest_error("too many scripts (65,535 at most)");
      }

      bank.waiting = compiled.waiting;
      bank.uses_self = compiled.uses_self;
      bank.maps = triggers.maps;
      bank.triggers = triggers.triggers;
      bank.reads = triggers.reads;
   }
}
