//! Renames of the battle followed into plugins' blocks.

use std::path::Path;

use super::store::schema_of;
use super::{OpenerStore, PluginData, Store};
use crate::battle::RenameChange;
use crate::error::Outcome;
use crate::plugins::connectors::schema::{path_text, rename_at};
use crate::plugins::{project, registry};

/// The lists of the battle whose entries blocks can name, and what a field calls such an entry.
const REFERENCE_OF_LIST: [(&str, &str); 5] = [
   ("species", "species"),
   ("moves", "move"),
   ("items", "item"),
   ("parties", "party"),
   ("presenters", "presenter"),
];

/// The blocks that name a record of a kind. With a new name they are changed, each file in an edit of its own.
fn follow<S: Store>(
   data: &PluginData<S>,
   kind: &str,
   (old, new): (&str, Option<&str>),
   label: &str,
) -> Outcome<Vec<String>> {
   let mut found = Vec::new();

   for connector in data.plugins()? {
      let plugin = &connector.id;

      for (point, field) in &connector.points {
         let paths = field.reference_paths(kind);

         if paths.is_empty() {
            continue;
         }

         for name in data.records(plugin, point)? {
            let target = data.target(point, &name)?;
            let document = data.store().document(&target.path)?;
            let block = target.block(&document.data(), plugin)?;
            let Some(mut block) = block else {
               continue;
            };
            let named: Vec<String> = paths
               .iter()
               .filter(|path| rename_at(&mut block, path, old, new) > 0)
               .map(|path| format!("{plugin} {point} {name}: {}", path_text(path)))
               .collect();

            if !named.is_empty() && new.is_some() {
               document.edit(label, |data| target.set_block(data, plugin, Some(block)))?;
            }

            found.extend(named);
         }
      }
   }

   Ok(found)
}

/// The blocks of the battle's game that name an entry; with a new name, they are changed in the rename's undo step.
pub fn follow_battle_rename(change: &RenameChange<'_>) -> Outcome<Vec<String>> {
   let Some((_, kind)) = REFERENCE_OF_LIST.iter().find(|(list, _)| *list == change.list) else {
      return Ok(Vec::new());
   };
   let known = registry::active().map(|own| own.project.clone());
   let Some(project) = known.or_else(|| project::game_naming(change.project.battle().path())) else {
      return Ok(Vec::new());
   };

   if !project::lists_connectors(&project) {
      return Ok(Vec::new());
   }

   let open = |path: &Path| match change.project.workspace().and_then(|own| own.find(path)) {
      Some(open) => change.project.game_document(path, open.schema()),
      None => change.project.game_document(path, &schema_of(path)?),
   };
   let store = OpenerStore::new(&open, change.project.documents());
   follow(
      &PluginData::new(&project, store),
      kind,
      (change.old, change.new),
      change.label,
   )
}
