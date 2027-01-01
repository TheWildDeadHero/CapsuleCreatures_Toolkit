//! The commands of a game's plugins. They are Python code, so the Python editor's command line runs them.

use std::path::Path;

use studio_core::plugins;
use studio_core::{Outcome, engine};

use crate::parser::Parser;

/// Exit status of a command line that cannot be read.
const WRONG_USE: u8 = 2;

const PROJECT: &str = "--project";
const ENGINE: &str = "--engine";

/// What the command line gives before its command is known.
pub struct Given {
   /// The game's project manifest.
   project: Result<Option<String>, String>,
   engine: Option<String>,
   /// The first word that is no option.
   command: Option<String>,
}

/// The value of an option in the words; an option without one is an error.
fn option(words: &[String], name: &str) -> Result<Option<String>, String> {
   let mut found = None;
   let mut words = words.iter().take_while(|word| *word != "--");

   while let Some(word) = words.next() {
      if let Some(value) = word.strip_prefix(name).and_then(|rest| rest.strip_prefix('=')) {
         found = Some(value.to_string());
      } else if word == name {
         let value = words.next().filter(|value| !value.starts_with("--"));
         let value = value.ok_or_else(|| format!("argument {name}: expected one argument"))?;
         found = Some(value.clone());
      }
   }

   Ok(found)
}

/// The place of the command in the words.
fn command_at(words: &[String]) -> Option<usize> {
   let mut at = 0;

   while let Some(word) = words.get(at) {
      if [PROJECT, ENGINE].contains(&word.as_str()) {
         at += 2;
      } else if word.starts_with('-') {
         at += 1;
      } else {
         return Some(at);
      }
   }

   None
}

impl Given {
   /// Reads the words of the command line.
   pub fn read(words: &[String]) -> Self {
      let at = command_at(words);
      let before = &words[..at.unwrap_or(words.len())];
      Self {
         // The plugins' commands must be known before the words are read, so the game counts wherever it stands.
         project: option(words, PROJECT),
         engine: option(before, ENGINE).ok().flatten(),
         command: at.map(|at| words[at].clone()),
      }
   }

   /// Loads the game's plugins and adds their commands. A status ends the program.
   pub fn load(&self, top: &mut Parser) -> Option<u8> {
      if let Some(folder) = &self.engine {
         engine::prefer_engine(Path::new(folder));
      }

      let project = match &self.project {
         Ok(project) => project.as_deref().filter(|own| !own.is_empty())?,
         Err(problem) => {
            eprintln!("usage: capsule-studio [{PROJECT} PROJECT]\ncapsule-studio: error: {problem}");
            return Some(WRONG_USE);
         }
      };
      let plugins = match plugins::use_game(Path::new(project)) {
         Ok(plugins) => plugins,
         Err(problem) => {
            eprintln!("capsule-studio: error: {PROJECT}: {problem}");
            return Some(WRONG_USE);
         }
      };

      for own in &plugins.commands {
         if top.existing(&own.group).is_none() {
            let plugin = plugins.plugins.iter().find(|plugin| plugin.id == own.plugin);
            let title = plugin.map_or(&own.plugin, |plugin| &plugin.title);
            top.command(&own.group, format!("{title} (extension {})", own.plugin))
               .commands_named("ACTION");
         }

         if let Some(group) = top.existing(&own.group) {
            group.command(&own.name, own.help.as_str());
         }
      }

      for (_, problem) in &plugins.errors {
         eprintln!("capsule-studio: plugin not loaded: {problem}");
      }

      None
   }

   /// Runs the command when it is a plugin's.
   pub fn run_plugin(&self, words: &[String]) -> Option<Outcome<u8>> {
      let command = self.command.as_ref()?;
      let plugins = plugins::active()?;
      let is_own = plugins.commands.iter().any(|own| own.group == *command);
      is_own.then(|| plugins::python::run_command_line(words))
   }
}
