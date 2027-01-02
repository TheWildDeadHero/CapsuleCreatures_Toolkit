//! What the game's plugins add to the Bestiary: importers, findings of their own checks, and tabs.

use std::path::Path;
use std::rc::Rc;

use super::source::Source;
use crate::bestiary::Bestiary;
use crate::documents::DocumentRef;
use crate::plugins;
use crate::plugins::registry::{Importer, Registry};
use crate::studio::form::{Element, Input, MenuItem};
use crate::studio::page::{Answer, Ask, AskKind};
use crate::studio::plugins::{NativeView, Said};
use crate::worlds::Diagnostic;

/// In front of an importer's name, in the name of its button and of its question.
const IMPORT: &str = "import.";

/// The button with the importers.
const IMPORT_MENU: &str = "import";

/// In front of the names of a tab's elements, which may be called as the page's own.
const ADDED: &str = "added.";

/// Between the kinds of a file dialog's filter.
const FILTER_MARK: &str = ";;";

/// The patterns of a file dialog's filter, which is written like `Tables (*.csv *.tsv);;All files (*)`.
fn patterns_of(filter: &str) -> Vec<&str> {
   filter
      .split(FILTER_MARK)
      .filter_map(|kind| kind.rsplit_once('(')?.1.split_once(')'))
      .flat_map(|(patterns, _)| patterns.split_whitespace())
      .collect()
}

/// What the plugins add to the Bestiary.
pub struct Added {
   plugins: Option<Rc<Registry>>,
   tabs: Vec<NativeView>,
   findings: Vec<Diagnostic>,
   /// What the bestiary was made of when the findings were looked for.
   key: String,
}

impl Added {
   /// What the plugins that are loaded add.
   pub fn new() -> Self {
      let plugins = plugins::active();
      let tabs = plugins.iter().flat_map(|plugins| plugins.bestiary_tabs.clone());
      Self {
         tabs: tabs.map(NativeView::new).collect(),
         plugins,
         findings: Vec::new(),
         key: String::new(),
      }
   }

   fn importers(&self) -> &[Importer] {
      self.plugins.as_deref().map_or(&[], |plugins| &plugins.importers)
   }

   /// The importers' menu; nothing when no plugin has one.
   pub fn import_menu(&self, has_bestiary: bool) -> Option<Element> {
      let item =
         |own: &Importer| MenuItem::new(format!("{IMPORT}{}", own.id), &own.title).with_tip(&own.description);
      let items: Vec<MenuItem> = self.importers().iter().map(item).collect();
      (!items.is_empty()).then(|| {
         Element::menu(IMPORT_MENU, "Import", items)
            .with_tip("Importers the game's plugins add")
            .when(has_bestiary)
      })
   }

   /// The tabs: their names, titles and contents.
   pub fn tabs(&self) -> impl Iterator<Item = &NativeView> {
      self.tabs.iter()
   }

   /// The tab of a name.
   fn tab_mut(&mut self, id: &str) -> Option<&mut NativeView> {
      self.tabs.iter_mut().find(|tab| tab.panel().id == id)
   }

   /// What the plugins' checks found.
   pub fn findings(&self) -> &[Diagnostic] {
      &self.findings
   }

   /// Runs the plugins' checks again when something they read changed.
   pub fn refresh(&mut self, bestiary: &Bestiary) {
      let Some(plugins) = &self.plugins else {
         return;
      };
      let key = bestiary.key();

      if key != self.key {
         self.findings = bestiary.plugin_findings(plugins);
         self.key = key;
      }
   }

   /// Asks for an importer's file. Gives whether the element is the importers' menu.
   pub fn press(&self, source: &mut Source, id: &str, input: &Input) -> bool {
      if id != IMPORT_MENU {
         return false;
      }

      let id = input.text().unwrap_or_default();
      let importer = id.strip_prefix(IMPORT).unwrap_or_default();

      if let Some(own) = self.importers().iter().find(|own| own.id == importer) {
         if source.bestiary().is_none() {
            source.explain("Import", "");
         } else {
            let patterns = patterns_of(&own.filter);
            source
               .desk
               .ask(Ask::path(id, AskKind::OpenFile, &own.title, &patterns));
         }
      }

      true
   }

   fn import(&self, source: &mut Source, importer: &str, path: &Path) {
      let Some(plugins) = &self.plugins else {
         return;
      };
      let Some(own) = plugins.importers.iter().find(|own| own.id == importer) else {
         return;
      };
      let report = source.run(&own.title, |bestiary| {
         bestiary.import(plugins, importer, path, &[])
      });

      if let Some(report) = report.filter(|report| !report.is_empty()) {
         source.desk.say(report.join("; "));
      }
   }

   /// What a tab shows.
   pub fn form(source: &Source, view: &NativeView) -> Element {
      view.form(&source.desk.game).prefixed(ADDED)
   }

   /// The document a tab changed last, while it has steps to undo or redo.
   pub fn document(&self, tab: &str) -> Option<DocumentRef> {
      let view = self.tabs.iter().find(|view| view.panel().id == tab)?;
      let document = view.document()?;
      document
         .undo_label()
         .or(document.redo_label())
         .is_some()
         .then_some(document)
   }

   /// Takes what the user did in a tab.
   pub fn input(&mut self, source: &mut Source, tab: &str, id: &str, input: &Input) {
      let (Some(view), Some(id)) = (self.tab_mut(tab), id.strip_prefix(ADDED)) else {
         return;
      };
      let Said {
         status,
         refused,
         changed,
      } = view.input(&source.desk.game, id, input);
      source.desk.touch();
      status.into_iter().for_each(|line| source.desk.say(line));
      changed.iter().for_each(|document| source.desk.follow(document));

      if let Some((label, problem)) = refused {
         source.desk.warn(&label, &problem);
      }
   }

   /// Takes the answer to a question of an importer. Gives whether it was one.
   pub fn answer(&self, source: &mut Source, id: &str, answer: &Answer) -> bool {
      let Some(importer) = id.strip_prefix(IMPORT) else {
         return false;
      };

      if let Some(path) = answer.value("path").filter(|path| !path.is_empty()) {
         self.import(source, importer, Path::new(path));
      }

      true
   }
}

#[cfg(test)]
mod tests {
   use super::patterns_of;

   #[test]
   fn a_filter_has_patterns() {
      assert_eq!(
         patterns_of("Tables (*.csv *.tsv);;All files (*)"),
         ["*.csv", "*.tsv", "*"]
      );
      assert_eq!(patterns_of("Tables (new) (*.csv)"), ["*.csv"]);
      assert!(patterns_of("anything").is_empty());
   }
}
