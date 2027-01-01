//! A battle compiled as its game would compile it, with what the documents hold now.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::game_files::{existing_file, targets};
use super::project::BattleProject;
use crate::compilers::battle::common::default_page;
use crate::compilers::battle::manifest::Sources;
use crate::compilers::battle::{CompileOptions, CompiledBattle, compile_battle};
use crate::compilers::manifest_paths::resolved;
use crate::documents::{DocumentRef, EFFECT_SOURCE_SCHEMA, SOURCE_TEXT_KEY};
use crate::error::Outcome;
use crate::json::Json;

/// The project manifest's key of the scripts.
const SCRIPTS_KEY: &str = "scripts";

/// A battle compiled for a platform, and the state of the documents it was compiled from.
pub struct Compiled {
   revisions: Vec<u64>,
   result: Outcome<Rc<CompiledBattle>>,
}

/// As [`BattleProject::target_errors`] for a thread of its own: `documents` stand for the files of their paths.
pub fn errors_for_targets(
   battle: &Path,
   scripts: Option<&Path>,
   documents: &HashMap<PathBuf, Json>,
) -> Vec<String> {
   let targets = match targets(battle) {
      Ok(targets) => targets,
      Err(error) => return vec![error.message().to_string()],
   };
   let sources: Sources<'_> = documents
      .iter()
      .map(|(path, data)| (resolved(path), data))
      .collect();
   let problem = |platform: &String| {
      let compiled = default_page().and_then(|page| {
         let options = CompileOptions {
            sources: &sources,
            page,
            platform: Some(platform),
            scripts,
         };
         compile_battle(battle, &options, &mut Vec::new())
      });
      let error = compiled.err()?;
      (!error.message().is_empty()).then(|| format!("{platform}: {}", error.message()))
   };
   targets.iter().filter_map(problem).collect()
}

impl BattleProject {
   /// The state of every document the compiled battle depends on; it changes with each edit.
   pub fn revisions(&self) -> Vec<u64> {
      self
         .documents()
         .iter()
         .map(|document| document.revision())
         .collect()
   }

   /// The manifest of the game's scripts, if it has one.
   pub fn scripts_manifest(&self) -> Option<PathBuf> {
      existing_file(self.battle().path(), SCRIPTS_KEY)
   }

   /// Compiles without keeping the result. Data in `replaced` stands for documents.
   pub(super) fn compile_with(
      &self,
      platform: Option<&str>,
      replaced: &HashMap<PathBuf, Json>,
      files: &mut Vec<PathBuf>,
   ) -> Outcome<CompiledBattle> {
      let documents = self.documents();
      let borrowed: Vec<_> = documents
         .iter()
         .map(|document| (resolved(document.path()), document.schema(), document.data()))
         .collect();
      let mut sources: Sources<'_> = HashMap::new();

      for (path, schema, data) in &borrowed {
         let source = if *schema == EFFECT_SOURCE_SCHEMA {
            data.get(SOURCE_TEXT_KEY)
         } else {
            Some(&**data)
         };
         sources.extend(source.map(|source| (path.clone(), source)));
      }

      sources.extend(replaced.iter().map(|(path, data)| (resolved(path), data)));
      let scripts = self.scripts_manifest();
      let options = CompileOptions {
         sources: &sources,
         page: default_page()?,
         platform,
         scripts: scripts.as_deref(),
      };
      compile_battle(self.battle().path(), &options, files)
   }

   /// The compiled battle for a platform (without one, the strictest), or why it does not compile. The result is
   /// kept until a document changes.
   pub fn compile(&self, platform: Option<&str>) -> Outcome<Rc<CompiledBattle>> {
      let revisions = self.revisions();
      let platform = platform.map(str::to_string);

      if let Some(known) = self.compiled.borrow().get(&platform)
         && known.revisions == revisions
      {
         return known.result.clone();
      }

      let result = self
         .compile_with(platform.as_deref(), &HashMap::new(), &mut Vec::new())
         .map(Rc::new);
      let compiled = Compiled {
         revisions,
         result: result.clone(),
      };
      self.compiled.borrow_mut().insert(platform, compiled);
      result
   }

   /// Why the battle does not compile as it is now, also in the middle of a step.
   pub fn error_now(&self) -> Option<String> {
      let result = self.compile_with(None, &HashMap::new(), &mut Vec::new());
      result.err().map(|error| error.message().to_string())
   }

   /// Why the battle does not compile for a platform.
   pub fn validate(&self, platform: Option<&str>) -> Option<String> {
      let result = self.compile(platform);
      result.err().map(|error| error.message().to_string())
   }

   /// The platforms its game is built for.
   pub fn targets(&self) -> Outcome<Vec<String>> {
      targets(self.battle().path())
   }

   /// What a document gives the compile: its data, or an effect file's text.
   pub fn source_of(document: &DocumentRef) -> Option<Json> {
      let data = document.data();

      if document.schema() == EFFECT_SOURCE_SCHEMA {
         data.get(SOURCE_TEXT_KEY).cloned()
      } else {
         Some(data.clone())
      }
   }

   /// Why the battle does not compile for the game's platforms, as "PLATFORM: PROBLEM".
   pub fn target_errors(&self) -> Vec<String> {
      let targets = match self.targets() {
         Ok(targets) => targets,
         Err(error) => return vec![error.message().to_string()],
      };
      let problem = |platform: &String| {
         let error = self.validate(Some(platform))?;
         (!error.is_empty()).then(|| format!("{platform}: {error}"))
      };
      targets.iter().filter_map(problem).collect()
   }

   /// Every file the compiled battle depends on.
   pub fn files(&self) -> Outcome<Vec<PathBuf>> {
      let mut files = Vec::new();
      self.compile_with(None, &HashMap::new(), &mut files)?;
      let own = self.documents();
      files.extend(own.iter().map(|document| document.path().to_path_buf()));
      let mut distinct: Vec<PathBuf> = Vec::new();

      for file in files {
         if !distinct.contains(&file) {
            distinct.push(file);
         }
      }

      Ok(distinct)
   }
}
