//! What the game's plugins add to the Bestiary: importers, findings of their own checks, and tabs, which are pages of
//! the Python editor.

use std::path::Path;
use std::rc::Rc;

use super::source::Source;
use crate::bestiary::Bestiary;
use crate::plugins;
use crate::plugins::registry::{Importer, Registry};
use crate::studio::form::{Element, Input, MenuItem};
use crate::studio::page::{Answer, Ask, AskKind};
use crate::studio::plugins::{Deed, PythonView};
use crate::worlds::Diagnostic;

/// In front of an importer's name, in the name of its button and of its question.
const IMPORT: &str = "import.";

/// The button with the importers.
const IMPORT_MENU: &str = "import";

/// The panel of the Python editor the plugins' tabs are in.
const PYTHON_PANEL: &str = "bestiary";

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
   tabs: Vec<PythonView>,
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
         tabs: tabs
            .map(|panel| PythonView::inside(panel, PYTHON_PANEL))
            .collect(),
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
   pub fn tabs(&self) -> impl Iterator<Item = &PythonView> {
      self.tabs.iter()
   }

   /// The tab of a name.
   fn tab_mut(&mut self, id: &str) -> Option<&mut PythonView> {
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

   fn take(source: &mut Source, title: &str, deed: Deed) {
      source.desk.touch();

      match deed {
         Deed::Nothing => {}
         Deed::Say(line) => source.desk.say(line),
         Deed::Warn(problem) => source.desk.warn(title, &problem),
         Deed::Ask(ask) => source.desk.ask(ask),
      }
   }

   /// Takes what the user did in a tab.
   pub fn input(&mut self, source: &mut Source, tab: &str, id: &str) {
      if let Some(view) = self.tab_mut(tab) {
         let deed = view.input(&source.desk.game, id);
         Self::take(source, &view.panel().title, deed);
      }
   }

   /// Takes the answer to a question of an importer, or of the tab in front. Gives whether it was one.
   pub fn answer(&mut self, source: &mut Source, tab: &str, id: &str, answer: &Answer) -> bool {
      if let Some(importer) = id.strip_prefix(IMPORT) {
         if let Some(path) = answer.value("path").filter(|path| !path.is_empty()) {
            self.import(source, importer, Path::new(path));
         }

         return true;
      }

      let Some(view) = self.tab_mut(tab) else {
         return false;
      };
      let deed = view.answer(&source.desk.game, id, answer);
      Self::take(source, &view.panel().title, deed);
      true
   }

   /// Whether a window of a tab is open.
   pub fn is_moving(&self) -> bool {
      self.tabs.iter().any(PythonView::is_open)
   }

   /// Looks whether the tabs' windows are still open.
   pub fn tick(&mut self, source: &mut Source, now: u64) {
      for view in &mut self.tabs {
         if let Some(deed) = view.tick(now) {
            Self::take(source, &view.panel().title, deed);
         }
      }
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
