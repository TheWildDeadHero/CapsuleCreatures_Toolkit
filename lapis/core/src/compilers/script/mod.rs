//! The compiler of the field scripts: it reads the sources a scripts manifest lists and makes the bank the engine's
//! script VM runs. Every problem is collected with its place, so an editor can show them all.

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

pub mod bank;
pub mod battle_data;
pub mod bestiary_names;
mod compiler;
pub mod declarations;
pub mod diagnostics;
mod emitter;
pub mod implicit;
pub mod language;
pub mod lexer;
pub mod parser;
pub mod save_shape;
pub mod settings;
pub mod surroundings;
pub mod tree;
pub mod world_data;

pub use bank::Bank;
pub use compiler::{CompiledScripts, compile};
pub use declarations::Declarations;
pub use diagnostics::{Diagnostic, Place, ScriptError, Severity};
pub use language::Language;
pub use surroundings::Surroundings;

use super::text_encoder::CodePage;
use crate::error::Outcome;

/// Compiles a manifest file as the engine's build does. The texts stand in for the files of the same names; without
/// a bestiary the manifest's own is read.
pub fn compile_file(
   path: &Path,
   texts: &HashMap<String, String>,
   page: Rc<CodePage>,
   bestiary: Option<&Path>,
) -> Outcome<CompiledScripts> {
   let manifest = surroundings::load(path)?;
   let folder = path.parent().unwrap_or(Path::new(""));

   match Surroundings::read(&manifest, folder) {
      Ok(mut surroundings) => {
         surroundings.bestiary = bestiary.map(Path::to_path_buf);
         compile(&manifest, folder, texts, &surroundings, page)
      }
      Err(unreadable) => Ok(CompiledScripts::failed(format!(
         "cannot read {} manifest: {}",
         unreadable.key,
         unreadable.error.message()
      ))),
   }
}
