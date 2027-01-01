//! Checks of a whole sequence: its names, macros, loops, jumps and stages.

use std::collections::HashSet;

use indexmap::IndexMap;

use super::Sequence;
use super::commands::{Command, Op, keys_of};
use super::values::{BYTE_BITS, HALF_BITS, buttons, is_list_item, unsigned};
use crate::compilers::manifests::{items_of, strip};
use crate::compilers::text_encoder::CodePage;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr, repr_text};
use crate::refuse;

/// The schema of sequence files.
const SCHEMA: &str = "capsule.sequence/1";

/// The keys of a sequence file.
const TOP_KEYS: [&str; 8] = [
   "schema",
   "id",
   "exits",
   "conditions",
   "lists",
   "macros",
   "start",
   "stages",
];

/// The keys of a stage.
const STAGE_KEYS: [&str; 8] = [
   "name",
   "flags",
   "skip",
   "timeout",
   "on",
   "combos",
   "tracks",
   "fast_forward",
];

/// What can end a stage, in the game's order.
const ENDINGS: [&str; 4] = ["done", "skip", "timeout", "song_end"];

/// The keys of a button combination.
const COMBO_KEYS: [&str; 4] = ["held", "pressed", "to", "cond"];

/// The keys of a stage's fast forward.
const FAST_FORWARD_KEYS: [&str; 3] = ["keys", "speed", "cond"];

/// The keys of a macro.
const MACRO_KEYS: [&str; 2] = ["params", "body"];

/// The flags of a stage, by bit.
const STAGE_FLAGS: [&str; 3] = ["reset_visuals", "seed_on_press", "exit_on_song_end"];

/// The flag that ends a stage with its song.
const SONG_END_FLAG: i64 = 4;

/// The most stages of a sequence.
const MAX_STAGES: usize = 128;

/// The most exits of a sequence.
const MAX_EXITS: usize = 127;

/// The most conditions, lists and button combinations of a sequence.
const MAX_SMALL: usize = 255;

/// The most commands of a sequence.
const MAX_COMMANDS: usize = 0xFFFF;

/// How deep loops nest.
const MAX_LOOP_DEPTH: usize = 2;

/// How deep macros nest.
const MAX_MACRO_DEPTH: usize = 8;

/// A target that is none.
const NO_TARGET: i64 = 0xFF;

/// Marks a target as an exit.
const EXIT_TARGET: i64 = 0x80;

/// The slowest fast forward.
const MIN_SPEED: i64 = 2;

/// The fastest fast forward.
const MAX_SPEED: i64 = 16;

/// How much a sequence may use at once.
#[derive(Debug, Clone, Copy)]
pub struct SequenceLimits {
   /// Tracks of one stage.
   pub tracks: usize,
   /// Sprites.
   pub sprites: i64,
   /// Sprites that turn or grow.
   pub affine: i64,
}

impl Default for SequenceLimits {
   fn default() -> Self {
      Self {
         tracks: 8,
         sprites: 16,
         affine: 4,
      }
   }
}

/// A compiled button combination.
#[derive(Debug, Clone, Copy)]
pub struct Combo {
   /// Buttons that must be down.
   pub held: i64,
   /// Buttons that must go down.
   pub pressed: i64,
   /// Where it leads.
   pub target: i64,
   /// The condition that must hold; 0 for none.
   pub condition: i64,
}

impl Combo {
   /// Whether this one always fires before a later one can.
   fn shadows(&self, later: &Combo) -> bool {
      if self.condition != 0 || self.held & !later.held != 0 {
         return false;
      }

      self.pressed == 0 || later.pressed != 0 && later.pressed & !self.pressed == 0
   }
}

/// A compiled stage.
#[derive(Debug, Clone, Default)]
pub struct Stage {
   /// Its first track.
   pub first_track: usize,
   /// How many tracks it has.
   pub tracks: usize,
   /// Its flags.
   pub flags: i64,
   /// The buttons that skip it.
   pub skip: i64,
   /// The frames after which it ends.
   pub timeout: i64,
   /// Where it goes on when it is done, skipped, timed out or its song ends.
   pub targets: [i64; 4],
   /// Its first button combination.
   pub first_combo: usize,
   /// How many button combinations it has.
   pub combos: usize,
   /// The buttons that speed it up.
   pub fast_buttons: i64,
   /// How much they do.
   pub fast_speed: i64,
   /// The condition for speeding it up; 0 for none.
   pub fast_condition: i64,
}

impl Stage {
   /// The stage's numbers in the game's order.
   pub fn to_json(&self) -> Json {
      let mut numbers = vec![
         self.first_track as i64,
         self.tracks as i64,
         self.flags,
         self.skip,
         self.timeout,
      ];
      numbers.extend(self.targets);
      numbers.extend([
         self.first_combo as i64,
         self.combos as i64,
         self.fast_buttons,
         self.fast_speed,
         self.fast_condition,
      ]);
      Json::array(numbers)
   }
}

/// A command that goes on at a label.
pub(super) struct Jump {
   position: usize,
   label: Json,
   at: String,
}

impl Jump {
   /// The jump at a position of a track.
   pub(super) fn new(position: usize, label: Option<&Json>, at: &str) -> Self {
      Self {
         position,
         label: label.cloned().unwrap_or_default(),
         at: at.to_string(),
      }
   }
}

/// The state while a sequence compiles.
pub(super) struct Compiler<'a> {
   pub(super) code_page: &'a CodePage,
   limits: SequenceLimits,
   manifest: &'a Json,
   stage_numbers: IndexMap<String, usize>,
   referenced: HashSet<usize>,
   expansions: usize,
   out: Sequence,
}

/// Compiles a sequence file.
pub fn compile_sequence(manifest: &Json, limits: SequenceLimits, code_page: &CodePage) -> Outcome<Sequence> {
   let manifest = strip(manifest);
   let mut compiler = Compiler::new(&manifest, limits, code_page)?;

   for stage in manifest.entries("stages") {
      compiler.stage(stage)?;
   }

   for (index, stage) in manifest.entries("stages").iter().enumerate() {
      if !compiler.referenced.contains(&index) {
         let name = shown(stage.get("name"));
         compiler.out.warnings.push(format!("stage {name} is unreachable"));
      }
   }

   if compiler.out.commands.len() > MAX_COMMANDS {
      refuse!("too many commands");
   }

   Ok(compiler.out)
}

/// A value that may be missing, as messages show it.
fn shown(value: Option<&Json>) -> String {
   repr(value.unwrap_or(&Json::Null))
}

/// What a value holds, each once and sorted: the keys of an object, the items of a list, the letters of a text.
fn members(value: &Json) -> Vec<Json> {
   let mut held: Vec<Json> = Vec::new();
   let all: Vec<Json> = match value {
      Json::Object(entries) => entries.keys().map(|key| key.as_str().into()).collect(),
      Json::Array(items) => items.clone(),
      Json::Text(text) => text.chars().map(|letter| letter.to_string().into()).collect(),
      _ => Vec::new(),
   };

   for member in all {
      if !held.contains(&member) {
         held.push(member);
      }
   }

   held.sort_by(|a, b| (a.as_integer(), a.as_text()).cmp(&(b.as_integer(), b.as_text())));
   held
}

/// The keys an object has and should not, sorted, as messages show them; nothing when all are known.
fn unknown_keys(value: &Json, known: &[&str]) -> Option<String> {
   let mut unknown = members(value);
   unknown.retain(|key| !key.as_text().is_some_and(|key| known.contains(&key)));
   (!unknown.is_empty()).then(|| repr(&Json::Array(unknown)))
}

/// A body with a macro's arguments filled in.
fn filled(node: &Json, with: &Json) -> Outcome<Json> {
   Ok(match node {
      Json::Text(text) if text.starts_with('$') && !is_list_item(Some(node)) => {
         let Some(value) = with.get(&text[1..]) else {
            refuse!("macro parameter {text} not supplied");
         };
         value.clone()
      }
      Json::Array(values) => {
         let values: Outcome<Vec<Json>> = values.iter().map(|value| filled(value, with)).collect();
         Json::array(values?)
      }
      Json::Object(entries) => {
         let mut out = Json::object([]);

         for (key, value) in entries {
            out.set(key, filled(value, with)?);
         }

         out
      }
      other => other.clone(),
   })
}

impl<'a> Compiler<'a> {
   /// Checks what stands outside of the stages.
   fn new(manifest: &'a Json, limits: SequenceLimits, code_page: &'a CodePage) -> Outcome<Self> {
      if let Some(unknown) = unknown_keys(manifest, &TOP_KEYS) {
         refuse!("unknown top-level keys {unknown}");
      }

      if manifest.text("schema") != Some(SCHEMA) {
         refuse!("schema must be '{SCHEMA}'");
      }

      for (key, most) in [
         ("exits", MAX_EXITS),
         ("conditions", MAX_SMALL),
         ("lists", MAX_SMALL),
      ] {
         let count = match manifest.get(key) {
            Some(Json::Text(letters)) => letters.chars().count(),
            _ => manifest.entries(key).len(),
         };
         let distinct = manifest.get(key).map_or(0, |names| members(names).len());

         if count > most || distinct < count {
            refuse!("{key}: at most {most} unique names");
         }
      }

      for (name, entry) in manifest
         .get("macros")
         .and_then(Json::as_object)
         .into_iter()
         .flatten()
      {
         if unknown_keys(entry, &MACRO_KEYS).is_some() || entry.list("body").is_none() {
            let name = repr_text(name);
            refuse!("macro {name}: needs 'body' (list) and optional 'params'");
         }
      }

      let stages = manifest.entries("stages");

      if !(1..=MAX_STAGES).contains(&stages.len()) {
         refuse!("stages: 1..{MAX_STAGES} required");
      }

      let mut stage_numbers = IndexMap::new();

      for (index, stage) in stages.iter().enumerate() {
         if stage_numbers.insert(shown(stage.get("name")), index).is_some() {
            refuse!("stage {} defined twice", shown(stage.get("name")));
         }
      }

      let Some(first) = stages[0].get("name") else {
         refuse!("'name'");
      };
      let begin = shown(manifest.get("start").or(Some(first)));
      let Some(start) = stage_numbers.get(&begin).copied() else {
         refuse!("start: unknown stage {begin}");
      };

      Ok(Self {
         code_page,
         limits,
         manifest,
         stage_numbers,
         referenced: HashSet::from([start]),
         expansions: 0,
         out: Sequence {
            id: manifest.get("id").cloned().unwrap_or("sequence".into()),
            start,
            ..Sequence::default()
         },
      })
   }

   /// The number of a stage or exit something leads to.
   pub(super) fn target(&mut self, reference: Option<&Json>, at: &str) -> Outcome<i64> {
      let Some(reference) = reference.filter(|reference| !reference.is_null()) else {
         return Ok(NO_TARGET);
      };
      let Some((kind, name)) = reference.as_text().and_then(|text| text.split_once(':')) else {
         refuse!("{at}: target must be 'stage:<name>' or 'exit:<name>'");
      };
      let shown = repr_text(name);

      match kind {
         "stage" => {
            let Some(index) = self.stage_numbers.get(&shown).copied() else {
               refuse!("{at}: unknown stage {shown}");
            };
            self.referenced.insert(index);
            Ok(index as i64)
         }
         "exit" => {
            let exits = self.manifest.entries("exits");
            let Some(index) = exits.iter().position(|exit| exit.as_text() == Some(name)) else {
               refuse!("{at}: unknown exit {shown} (declare it in 'exits')");
            };
            Ok(EXIT_TARGET | index as i64)
         }
         _ => refuse!("{at}: bad target kind {}", repr_text(kind)),
      }
   }

   /// The number of a declared name, counted from 1.
   fn declared(&self, kind: &str, name: Option<&Json>, at: &str) -> Outcome<i64> {
      let names = self.manifest.entries(&format!("{kind}s"));
      let found = names.iter().position(|entry| Some(entry) == name);
      let Some(index) = found else {
         refuse!("{at}: unknown {kind} {} (declare it in '{kind}s')", shown(name));
      };
      Ok(index as i64 + 1)
   }

   /// The number of a condition.
   pub(super) fn condition(&self, name: Option<&Json>, at: &str) -> Outcome<i64> {
      self.declared("condition", name, at)
   }

   /// The number of a list.
   pub(super) fn list(&self, name: Option<&Json>, at: &str) -> Outcome<i64> {
      self.declared("list", name, at)
   }

   /// A sprite's slot; sprites that turn or grow have the first ones.
   pub(super) fn sprite_slot(&mut self, value: Option<&Json>, at: &str, is_affine: bool) -> Outcome<i64> {
      let slot = unsigned(value, BYTE_BITS, at, "slot")?;
      let (limit, reason) = match is_affine {
         true => (self.limits.affine, " (affine ramps use the first slots)"),
         false => (self.limits.sprites, ""),
      };

      if slot >= limit {
         refuse!("{at}: sprite slot {slot} >= {limit}{reason}");
      }

      self.out.used_sprites = self.out.used_sprites.max(slot + 1);

      if is_affine {
         self.out.used_affine = self.out.used_affine.max(slot + 1);
      }

      Ok(slot)
   }

   /// A track with its macros written out.
   fn expand(&mut self, track: &[Json], at: &str, depth: usize) -> Outcome<Vec<Json>> {
      if depth > MAX_MACRO_DEPTH {
         refuse!("{at}: macros nested more than {MAX_MACRO_DEPTH} deep (recursive?)");
      }

      let mut out = Vec::new();

      for (index, command) in track.iter().enumerate() {
         if command.text("op") != Some("use") {
            out.push(command.clone());
            continue;
         }

         let name = shown(command.get("macro"));
         let macros = self.manifest.get("macros");
         let found = command.text("macro").and_then(|name| macros?.get(name));
         let Some(entry) = found else {
            refuse!("{at} cmd {index}: unknown macro {name}");
         };
         let mut with = command.clone();
         with.remove("op");
         with.remove("macro");
         let given = members(&with);
         let wanted = entry.get("params").map(members).unwrap_or_default();

         if given != wanted {
            let (wanted, given) = (repr(&Json::Array(wanted)), repr(&Json::Array(given)));
            refuse!("{at} cmd {index}: macro {name} takes {wanted}, got {given}");
         }

         self.expansions += 1;
         let body = self.macro_body(entry.entries("body"), &with)?;
         let inside = format!(
            "{at} > macro {}",
            plain(command.get("macro").unwrap_or(&Json::Null))
         );
         out.extend(self.expand(&body, &inside, depth + 1)?);
      }

      Ok(out)
   }

   /// A macro's commands with its arguments, and with labels of their own.
   fn macro_body(&self, body: &[Json], with: &Json) -> Outcome<Vec<Json>> {
      let tag = format!("#{}", self.expansions);
      let labels: Vec<&Json> = body
         .iter()
         .filter(|command| command.text("op") == Some("label"))
         .map(|command| command.get("name").unwrap_or(&Json::Null))
         .collect();
      let mut out = Vec::new();

      for command in body {
         let mut command = filled(command, with)?;
         let key = match command.text("op") {
            Some("label") => Some("name"),
            Some("jump" | "if") => Some("to").filter(|key| {
               let to = command.get(key).unwrap_or(&Json::Null);
               labels.contains(&to)
            }),
            _ => None,
         };

         if let Some(key) = key {
            let name = plain(command.get(key).unwrap_or(&Json::Null));
            command.set(key, format!("{name}{tag}"));
         }

         out.push(command);
      }

      Ok(out)
   }

   /// The game's commands of one track.
   fn track(&mut self, track: &[Json], at: &str) -> Outcome<Vec<Command>> {
      let track = self.expand(track, at, 0)?;
      let mut labels: IndexMap<String, usize> = IndexMap::new();
      let mut out: Vec<Command> = Vec::new();
      let mut jumps = Vec::new();
      let mut loops: Vec<(usize, String)> = Vec::new();

      for (index, command) in track.iter().enumerate() {
         let at = format!("{at} cmd {index}");
         let Some(op) = command.get("op") else {
            refuse!("{at}: command must be an object with 'op'");
         };
         let known = op.as_text().and_then(|name| Some((name, keys_of(name)?)));
         let Some((op, keys)) = known else {
            refuse!("{at}: unknown op {}", repr(op));
         };

         if let Some(unknown) = unknown_keys(command, &[keys, &["op"]].concat()) {
            refuse!("{at}: unknown keys {unknown} for {op}");
         }

         if op == "label" {
            let name = shown(command.get("name"));

            if labels.contains_key(&name) {
               refuse!("{at}: label {name} defined twice");
            }

            labels.insert(name, out.len());
            continue;
         }

         if op == "repeat" || op == "for_each" {
            if loops.len() >= MAX_LOOP_DEPTH {
               refuse!("{at}: loops nested deeper than {MAX_LOOP_DEPTH}");
            }

            loops.push((out.len(), op.to_string()));
         }

         if op == "next" {
            let Some((start, kind)) = loops.pop() else {
               refuse!("{at}: next without repeat/for_each");
            };

            if !out[start + 1..].iter().any(Command::takes_time) {
               refuse!("{at}: {kind} body has no wait (would run in zero time)");
            }

            out[start].c = out.len() as i64 + 1;
            out.push(Command::new(Op::Next, 0, 0, 0));
            continue;
         }

         let is_in_list = loops.iter().any(|(_, kind)| kind == "for_each");

         if is_list_item(command.get("asset")) && !is_in_list {
            refuse!("{at}: $item used outside for_each");
         }

         let encoded = self.encode(op, command, &at, &mut jumps, out.len())?;
         out.extend(encoded);
      }

      if let Some((_, kind)) = loops.last() {
         refuse!("{at}: {kind} without next");
      }

      if !out
         .last()
         .is_some_and(|last| matches!(last.op, Op::End | Op::Jump | Op::Goto))
      {
         out.push(Command::new(Op::End, 0, 0, 0));
      }

      connect(&mut out, &jumps, &labels)?;
      Ok(out)
   }

   /// A stage's button combination.
   fn combo(&mut self, combo: &Json, at: &str) -> Outcome<Combo> {
      if let Some(unknown) = unknown_keys(combo, &COMBO_KEYS) {
         refuse!("{at}: unknown keys {unknown}");
      }

      let held = buttons(combo.get("held"), at)?;
      let pressed = buttons(combo.get("pressed"), at)?;

      if held == 0 && pressed == 0 {
         refuse!("{at}: combo needs 'held' and/or 'pressed' keys");
      }

      let condition = self.optional_condition(combo, at)?;
      let target = self.target(combo.get("to"), at)?;
      Ok(Combo {
         held,
         pressed,
         target,
         condition,
      })
   }

   /// The number of an entry's condition; 0 when it has none.
   fn optional_condition(&self, entry: &Json, at: &str) -> Outcome<i64> {
      match entry.given("cond") {
         Some(name) => self.condition(Some(name), at),
         None => Ok(0),
      }
   }

   /// Compiles a stage.
   fn stage(&mut self, stage: &Json) -> Outcome<()> {
      let at = format!("stage {}", shown(stage.get("name")));
      let nothing = Json::object([]);
      let on = stage.get("on").unwrap_or(&nothing);

      if let Some(unknown) = unknown_keys(stage, &STAGE_KEYS) {
         refuse!("{at}: unknown keys {unknown}");
      }

      if let Some(unknown) = unknown_keys(on, &ENDINGS) {
         refuse!("{at}: unknown 'on' keys {unknown}");
      }

      let mut out = Stage {
         flags: stage_flags(stage, &at)?,
         first_track: self.out.tracks.len(),
         ..Stage::default()
      };
      self.tracks(stage, &at)?;
      out.tracks = self.out.tracks.len() - out.first_track;
      out.skip = buttons(stage.get("skip"), &at)?;
      let zero = Json::from(0);
      out.timeout = unsigned(
         Some(stage.get("timeout").unwrap_or(&zero)),
         HALF_BITS,
         &at,
         "timeout",
      )?;
      let ends_with_song = out.flags & SONG_END_FLAG != 0;

      if out.skip != 0 && !on.has("skip") {
         refuse!("{at}: 'skip' keys set but no on.skip target");
      }

      if out.timeout != 0 && !on.has("timeout") {
         refuse!("{at}: 'timeout' set but no on.timeout target");
      }

      if ends_with_song && !on.has("song_end") {
         refuse!("{at}: exit_on_song_end needs an on.song_end target");
      }

      if on.has("song_end") && !ends_with_song {
         let warning = format!("{at}: on.song_end ignored without the exit_on_song_end flag");
         self.out.warnings.push(warning);
      }

      self.fast_forward(stage.given("fast_forward"), &mut out, &at)?;
      out.first_combo = self.out.combos.len();
      self.combos(stage, &at)?;
      out.combos = self.out.combos.len() - out.first_combo;

      for (target, key) in out.targets.iter_mut().zip(ENDINGS) {
         *target = self.target(on.get(key), &at)?;
      }

      if out.combos == 0 && out.targets.iter().all(|target| *target == NO_TARGET) {
         let warning = format!("{at}: stage has no exit (relies on goto commands)");
         self.out.warnings.push(warning);
      }

      self.out.stages.push(out);
      Ok(())
   }

   /// Compiles a stage's tracks.
   fn tracks(&mut self, stage: &Json, at: &str) -> Outcome<()> {
      let tracks = items_of(stage.get("tracks"));
      let most = self.limits.tracks;

      if !(1..=most).contains(&tracks.len()) {
         refuse!("{at}: 1..{most} tracks required");
      }

      self.out.used_tracks = self.out.used_tracks.max(tracks.len());

      for (index, track) in tracks.iter().enumerate() {
         self.out.tracks.push(self.out.commands.len());
         let commands = self.track(&items_of(Some(track)), &format!("{at} track {index}"))?;
         self.out.commands.extend(commands);
      }

      Ok(())
   }

   /// Reads how a stage can be sped up.
   fn fast_forward(&self, entry: Option<&Json>, stage: &mut Stage, at: &str) -> Outcome<()> {
      let Some(entry) = entry else {
         return Ok(());
      };

      if let Some(unknown) = unknown_keys(entry, &FAST_FORWARD_KEYS) {
         refuse!("{at}: unknown fast_forward keys {unknown}");
      }

      let slowest = Json::from(MIN_SPEED);
      stage.fast_buttons = buttons(entry.get("keys"), at)?;
      stage.fast_speed = unsigned(
         Some(entry.get("speed").unwrap_or(&slowest)),
         BYTE_BITS,
         at,
         "speed",
      )?;

      if stage.fast_buttons == 0 || !(MIN_SPEED..=MAX_SPEED).contains(&stage.fast_speed) {
         refuse!("{at}: fast_forward needs keys and a speed of {MIN_SPEED}..{MAX_SPEED}");
      }

      stage.fast_condition = self.optional_condition(entry, at)?;
      Ok(())
   }

   /// Compiles a stage's button combinations.
   fn combos(&mut self, stage: &Json, at: &str) -> Outcome<()> {
      let mut combos: Vec<Combo> = Vec::new();

      for (index, combo) in items_of(stage.get("combos")).iter().enumerate() {
         combos.push(self.combo(combo, &format!("{at} combo {index}"))?);
      }

      for (later, combo) in combos.iter().enumerate() {
         if let Some(earlier) = combos[..later].iter().position(|earlier| earlier.shadows(combo)) {
            refuse!(
               "{at}: combo {later} can never fire (shadowed by combo {earlier}; list more specific combos first)"
            );
         }
      }

      if self.out.combos.len() + combos.len() > MAX_SMALL {
         refuse!("more than {MAX_SMALL} combos in total");
      }

      self.out.combos.extend(combos);
      Ok(())
   }
}

/// The bits of a stage's flags.
fn stage_flags(stage: &Json, at: &str) -> Outcome<i64> {
   let bit = |flag: &Json| {
      let found = STAGE_FLAGS
         .iter()
         .position(|known| Some(*known) == flag.as_text());
      found.map(|bit| 1 << bit).ok_or_else(|| {
         let shown = repr(flag);
         StudioError::new(format!("{at}: unknown flag {shown}"))
      })
   };
   items_of(stage.get("flags"))
      .iter()
      .try_fold(0, |flags, flag| Ok(flags | bit(flag)?))
}

/// Fills in where jumps lead; refuses loops in which no time passes.
fn connect(out: &mut [Command], jumps: &[Jump], labels: &IndexMap<String, usize>) -> Outcome<()> {
   for jump in jumps {
      let (at, label) = (&jump.at, repr(&jump.label));
      let Some(to) = labels.get(&label).copied() else {
         refuse!("{at}: unknown label {label}");
      };
      out[jump.position].b = to as i64;

      if to <= jump.position && !out[to..jump.position].iter().any(Command::takes_time) {
         refuse!("{at}: loop back to {label} has no wait (would spin forever)");
      }
   }

   Ok(())
}
