//! The commands of manifests as the page lists them, with their progress and a report.

use std::path::{Path, PathBuf};

use super::checks::{Findings, Sizes, check, read_usage};
use super::manifest::{Command, CommandKind, Manifest, load_all};
use super::steps::step_line;
use crate::error::Outcome;

/// What a script native is, by how its reason starts.
const NATIVE_CLASSES: [(&str, &str); 6] = [
   ("game-specific", "Game-specific rules"),
   ("implemented natively", "Implemented, not converted"),
   ("waits for", "Waiting for a feature"),
   ("stand-in", "Stand-ins"),
   ("not implemented", NOT_IMPLEMENTED),
   ("unclassified", "Unclassified"),
];

/// The class that is split by milestone.
const NOT_IMPLEMENTED: &str = "Not implemented";

/// The class of any other reason.
const OTHER_CLASS: &str = "Other";

/// A whole in percent.
const PERCENT: usize = 100;

/// A command as the page lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandRow {
   /// The command table it is in.
   pub table: String,
   /// Its number.
   pub id: i64,
   /// Its name.
   pub name: String,
   /// What it is.
   pub kind: CommandKind,
   /// Its manifest's name.
   pub manifest: String,
   /// Who owns it.
   pub owner: String,
   /// Its tier.
   pub tier: i64,
   /// Whether it may wait.
   pub waits: bool,
   /// Bytes it takes; nothing when that varies.
   pub size: Option<i64>,
   /// A native's C++ function.
   pub symbol: String,
   /// Why a native is one.
   pub reason: String,
   /// Its operands, as "name: type".
   pub operands: Vec<String>,
   /// Its steps, a line each.
   pub steps: Vec<String>,
   /// How far the check of the steps that could replace a native is; empty without any.
   pub parity: String,
   /// The glitches it takes part in.
   pub glitches: Vec<String>,
   /// How often the banks use it, when that is known.
   pub uses: Option<i64>,
   /// Bytes of a native in the build, when they are known.
   pub built_bytes: Option<i64>,
   /// Whether the game runs a script native; nothing for the other commands.
   pub is_implemented: Option<bool>,
   /// A script native's milestone.
   pub milestone: String,
   /// Bytes of a script native's owner in the build, when they are known.
   pub owner_bytes: Option<i64>,
}

/// How far a command table is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableSummary {
   /// The table.
   pub table: String,
   /// Its commands.
   pub commands: usize,
   /// The machine's own.
   pub generic: usize,
   /// The aliases.
   pub aliases: usize,
   /// The natives.
   pub natives: usize,
   /// Natives that proved steps could replace.
   pub proven: usize,
   /// Commands no bank uses, when that is known.
   pub unused: Option<usize>,
}

impl TableSummary {
   /// The aliases' share of the commands, in percent.
   pub fn alias_percent(&self) -> usize {
      (self.aliases * PERCENT).checked_div(self.commands).unwrap_or(0)
   }
}

/// Manifests read together.
#[derive(Clone, Debug, Default)]
pub struct Extensions {
   /// Every command, by manifest and number.
   pub rows: Vec<CommandRow>,
   /// What the checks found wrong.
   pub errors: Vec<String>,
   /// What the checks warn of.
   pub warnings: Vec<String>,
   /// The tables whose usage is known.
   counted: Vec<String>,
}

/// What kind of native a script native is, from its reason.
pub fn native_class(reason: &str) -> &'static str {
   NATIVE_CLASSES
      .iter()
      .find(|(start, _)| reason.starts_with(start))
      .map_or(OTHER_CLASS, |(_, class)| *class)
}

fn row_of(manifest: &Manifest, command: &Command) -> CommandRow {
   let operands = command.operands.iter();
   CommandRow {
      table: manifest.key.clone(),
      id: command.id,
      name: command.name.clone(),
      kind: command.kind,
      manifest: manifest.name.clone(),
      owner: command.owner.clone(),
      tier: command.tier,
      waits: command.waits,
      size: command.size,
      symbol: command.symbol.clone(),
      reason: command.reason.clone(),
      operands: operands
         .map(|operand| format!("{}: {}", operand.name, operand.type_name))
         .collect(),
      steps: command.steps.iter().map(step_line).collect(),
      parity: command.parity.clone(),
      glitches: command.glitches.clone(),
      uses: None,
      built_bytes: None,
      is_implemented: None,
      milestone: String::new(),
      owner_bytes: None,
   }
}

impl Extensions {
   /// Reads and checks manifests, with usage records and the sizes of a build when there are some.
   pub fn load(manifests: &[PathBuf], usage: &[PathBuf], sizes: Option<&Path>) -> Outcome<Self> {
      let manifests = load_all(manifests)?;
      let usage = read_usage(usage)?;
      let sizes = sizes.map(Sizes::read).transpose()?.unwrap_or_default();
      let Findings { errors, warnings } = check(&manifests, &usage)?;
      let mut rows = Vec::new();

      for manifest in &manifests {
         let counts = usage.get(&manifest.key);
         let mut commands: Vec<&Command> = manifest.commands.values().collect();
         commands.sort_by_key(|command| command.id);

         for command in commands {
            let mut row = row_of(manifest, command);
            row.uses = counts.map(|counts| counts.get(&command.name).copied().unwrap_or(0));

            if manifest.is_script_natives() {
               row.is_implemented = Some(command.is_implemented);
               row.milestone.clone_from(&command.milestone);
               row.uses = row.uses.or(command.counted_uses);
               row.owner_bytes = sizes.of_owner(manifest, &command.owner);
            } else if command.kind == CommandKind::Native {
               row.built_bytes = sizes.of_function(&command.symbol);
            }

            rows.push(row);
         }
      }

      Ok(Self {
         rows,
         errors,
         warnings,
         counted: usage.keys().cloned().collect(),
      })
   }

   /// The command tables, in the manifests' order.
   pub fn tables(&self) -> Vec<&str> {
      let mut tables: Vec<&str> = Vec::new();

      for row in &self.rows {
         if !tables.contains(&row.table.as_str()) {
            tables.push(&row.table);
         }
      }

      tables
   }

   /// How far each table is.
   pub fn summary(&self) -> Vec<TableSummary> {
      let of = |table: &str| {
         let rows = || self.rows.iter().filter(|row| row.table == table);
         let count = |kind: CommandKind| rows().filter(|row| row.kind == kind).count();
         let is_counted = self.counted.iter().any(|known| known == table);
         TableSummary {
            table: table.to_string(),
            commands: rows().count(),
            generic: count(CommandKind::Generic),
            aliases: count(CommandKind::Alias),
            natives: count(CommandKind::Native),
            proven: rows()
               .filter(|row| row.kind == CommandKind::Native && row.parity == "proven")
               .count(),
            unused: is_counted.then(|| rows().filter(|row| row.uses == Some(0)).count()),
         }
      };
      self.tables().into_iter().map(of).collect()
   }

   /// The script natives by what they are: each class with its natives and their uses.
   pub fn native_classes(&self) -> Vec<(String, usize, i64)> {
      let mut classes: Vec<(usize, String, usize, i64)> = Vec::new();

      for row in &self.rows {
         if row.kind != CommandKind::Native || row.is_implemented.is_none() {
            continue;
         }

         let class = native_class(&row.reason);
         let order = NATIVE_CLASSES
            .iter()
            .position(|(_, known)| *known == class)
            .unwrap_or(NATIVE_CLASSES.len());
         let label = if class == NOT_IMPLEMENTED && !row.milestone.is_empty() {
            format!("{class} ({})", row.milestone)
         } else {
            class.to_string()
         };
         let uses = row.uses.unwrap_or(0);

         match classes.iter_mut().find(|(_, known, ..)| *known == label) {
            Some((_, _, natives, all_uses)) => {
               *natives += 1;
               *all_uses += uses;
            }
            None => classes.push((order, label, 1, uses)),
         }
      }

      classes.sort();
      classes
         .into_iter()
         .map(|(_, label, natives, uses)| (label, natives, uses))
         .collect()
   }

   /// The commands of a table (every one's without), of some kinds, with a text in their name or reason.
   pub fn filtered(&self, table: Option<&str>, kinds: &[CommandKind], text: &str) -> Vec<&CommandRow> {
      let wanted = text.to_lowercase();
      let has_text = |row: &CommandRow| {
         [&row.name, &row.reason]
            .iter()
            .any(|text| text.to_lowercase().contains(&wanted))
      };
      self
         .rows
         .iter()
         .filter(|row| {
            table.is_none_or(|table| row.table == table) && kinds.contains(&row.kind) && has_text(row)
         })
         .collect()
   }

   /// The natives with their owners, sizes and reasons, below a line for each table and each class.
   pub fn report(&self) -> String {
      let mut lines = Vec::new();

      for summary in self.summary() {
         let generic = match summary.generic {
            0 => String::new(),
            count => format!("{count} generic, "),
         };
         let unused = summary
            .unused
            .map(|count| format!(", {count} unused"))
            .unwrap_or_default();
         lines.push(format!(
            "{}: {} ops, {generic}{} aliases ({}%), {} natives{unused}",
            summary.table,
            summary.commands,
            summary.aliases,
            summary.alias_percent(),
            summary.natives
         ));
      }

      for (label, natives, uses) in self.native_classes() {
         lines.push(format!("{label}: {natives} natives, {uses} uses"));
      }

      for row in self.rows.iter().filter(|row| row.kind == CommandKind::Native) {
         let size = match row.built_bytes.or(row.owner_bytes) {
            Some(bytes) => format!("{bytes} B"),
            None => "-".to_string(),
         };
         lines.push(format!(
            "{}\t{:#04x}\t{}\t{}\t{size}\t{}",
            row.table, row.id, row.name, row.owner, row.reason
         ));
      }

      lines.join("\n") + "\n"
   }
}
