//! What a game's plugins do with its bestiary.

use std::path::Path;

use super::Bestiary;
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::plugins::registry::Registry;
use crate::worlds::Diagnostic;

impl Bestiary {
   /// The documents whose unsaved changes count.
   fn open_documents(&self) -> Vec<DocumentRef> {
      let mut documents = match &self.world {
         Some(world) => world.workspace().documents(),
         None => Vec::new(),
      };
      documents.extend([self.project.clone(), self.document.clone()]);
      documents
   }

   fn world_file(&self) -> Option<&Path> {
      self.world.as_deref().map(|world| world.file().path())
   }

   /// What the plugins' own checks find.
   pub fn plugin_findings(&self, plugins: &Registry) -> Vec<Diagnostic> {
      plugins.check_bestiary(self.project.path(), self.world_file(), &self.open_documents())
   }

   /// Runs a plugin's importer on a file, as one undo step that is refused like any other change. Gives its report.
   pub fn import(
      &self,
      plugins: &Registry,
      importer: &str,
      source: &Path,
      options: &[String],
   ) -> Outcome<Vec<String>> {
      let importer = plugins.importer(importer)?;
      let imported = plugins.import_bestiary(
         self.project.path(),
         &importer.id,
         (source, options),
         self.world_file(),
         &self.open_documents(),
      )?;
      self.change(&importer.title, |data| {
         *data = imported.data;
         Ok(())
      })?;
      Ok(imported.report)
   }
}
