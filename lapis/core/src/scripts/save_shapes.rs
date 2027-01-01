//! The parts of a game's save and the history that lets older saves load after its flags or variables changed.
//! Record a release's shapes before changing them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::compilers::script::save_shape::{self, DROPPED, Shape};
use crate::compilers::script::surroundings::load;
use crate::compilers::script::{CompiledScripts, compile_file};
use crate::compilers::text_encoder::default_page;
use crate::error::Outcome;
use crate::json::plain;
use crate::refuse;

/// Compiles a manifest; scripts with errors are refused.
fn compiled(manifest: &Path) -> Outcome<CompiledScripts> {
   let compiled = compile_file(manifest, &HashMap::new(), default_page()?, None)?;

   if let Some(error) = compiled.errors().next() {
      refuse!(
         "{}: the scripts do not compile ({})",
         manifest.display(),
         error.message
      );
   }

   Ok(compiled)
}

/// The history file of a scripts manifest.
pub fn history_path(manifest: &Path) -> Outcome<PathBuf> {
   Ok(save_shape::history_path(manifest, &load(manifest)?))
}

/// The shapes of the parts of a game's save.
pub fn shapes(manifest: &Path) -> Outcome<Vec<Shape>> {
   Ok(save_shape::shapes(&compiled(manifest)?))
}

/// The shapes of a build's parts, with whether the history holds each.
fn rows(manifest: &Path, compiled: &CompiledScripts) -> Outcome<Vec<(Shape, bool)>> {
   let history = save_shape::load_history(&history_path(manifest)?)?;
   let is_recorded = |shape: &Shape| {
      shape.hash == 0
         || history
            .iter()
            .any(|known| (&known.bank, known.hash) == (&shape.bank, shape.hash))
   };
   let shapes = save_shape::shapes(compiled).into_iter();
   Ok(shapes
      .map(|shape| {
         let known = is_recorded(&shape);
         (shape, known)
      })
      .collect())
}

/// Adds the build's shapes the history does not hold. Gives how many those are.
pub fn record(manifest: &Path) -> Outcome<usize> {
   save_shape::record(&compiled(manifest)?, &history_path(manifest)?)
}

/// The build's shapes the history does not hold.
pub fn unrecorded(manifest: &Path) -> Outcome<Vec<String>> {
   let shapes = rows(manifest, &compiled(manifest)?)?.into_iter();
   let missing = shapes.filter(|(_, is_recorded)| !is_recorded);
   Ok(missing
      .map(|(shape, _)| format!("{} 0x{:08X}", shape.bank, shape.hash))
      .collect())
}

/// The shapes, then where the entries of the recorded older ones go, one per line.
pub fn lines(manifest: &Path) -> Outcome<Vec<String>> {
   let compiled = compiled(manifest)?;
   let mut lines = Vec::new();

   for (shape, is_recorded) in rows(manifest, &compiled)? {
      lines.push(format!(
         "{:16} 0x{:08X} {} B {} entries{}",
         shape.bank,
         shape.hash,
         plain(&shape.bytes),
         shape.entries.len(),
         if is_recorded { "" } else { "  (not recorded)" }
      ));
   }

   for remap in save_shape::remaps(&compiled, &compiled.history) {
      let dropped = remap.moves.iter().filter(|(_, to, ..)| *to == DROPPED).count();
      lines.push(format!(
         "recorded {} 0x{:08X}: {} kept, {dropped} dropped",
         remap.bank,
         remap.from_hash,
         remap.moves.len() - dropped
      ));
   }

   Ok(lines)
}
