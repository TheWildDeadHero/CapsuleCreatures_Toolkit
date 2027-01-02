//! What other areas add to the map editor: tools, overlays and hover texts. The page shows them beside its own.

use std::cell::{self, RefCell};
use std::rc::Rc;

use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::studio::GameRef;
use crate::studio::canvas::Paint;
use crate::studio::form::{Element, Input, Kind};
use crate::studio::{map_contents, plugins};
use crate::worlds::format::Cell;
use crate::worlds::{Diagnostic, Severity, Validator, World};

/// The map that tools and overlays work on, and the way to change it.
pub struct MapContext {
   world: Rc<World>,
   map_name: String,
   status: RefCell<Option<String>>,
   changed: RefCell<Option<DocumentRef>>,
}

impl MapContext {
   /// A map of a world.
   pub fn new(world: &Rc<World>, map_name: &str) -> Self {
      Self {
         world: world.clone(),
         map_name: map_name.to_string(),
         status: RefCell::default(),
         changed: RefCell::default(),
      }
   }

   /// The world.
   pub fn world(&self) -> &Rc<World> {
      &self.world
   }

   /// The map's name.
   pub fn map_name(&self) -> &str {
      &self.map_name
   }

   /// The map's document; nothing when it cannot be opened.
   pub fn document(&self) -> Option<DocumentRef> {
      self.world.map(&self.map_name).ok()
   }

   /// Changes the map in one undo step; edits of other documents inside it belong to the step. A refusal is shown
   /// to the user, and undoes what was changed. Tells whether the change went through.
   pub fn edit<T>(&self, label: &str, change: impl FnOnce() -> Outcome<T>) -> Option<T> {
      match self.document()?.step(label, change) {
         Ok(value) => Some(value),
         Err(refused) => {
            self.show_status(refused.to_string());
            None
         }
      }
   }

   /// Shows a short message.
   pub fn show_status(&self, text: impl Into<String>) {
      self.status.replace(Some(text.into()));
   }

   /// The message to show, once.
   pub fn take_status(&self) -> Option<String> {
      self.status.take()
   }

   /// Undo and Redo act on another document than the map from now on: a change was made in it.
   pub fn follow(&self, document: DocumentRef) {
      self.changed.replace(Some(document));
   }

   /// The other document Undo and Redo are to act on, once.
   pub fn take_changed(&self) -> Option<DocumentRef> {
      self.changed.take()
   }
}

/// How a tool collects the cells it is used on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeKind {
   /// The cells a drag passes; with Shift, a rectangle.
   Line,
   /// The rectangle a drag spans.
   Rectangle,
   /// The one cell clicked.
   Click,
}

/// A tool another area adds, shown after the page's own.
pub trait ToolExtension {
   /// The area that adds it, as the tip names it: "events".
   fn area(&self) -> &str;

   /// Its name, unique in the area.
   fn id(&self) -> &str;

   /// The button's text.
   fn label(&self) -> &str;

   /// The button's tip.
   fn tip(&self) -> &str;

   /// How it collects cells.
   fn stroke(&self) -> StrokeKind;

   /// Uses it on cells. Change the map with [`MapContext::edit`]; an error is shown with the tool's name.
   fn apply(&self, map: &MapContext, cells: &[Cell]) -> Outcome<()>;

   /// Its settings, shown under the tools while it is chosen. The ids need only be unique in the tool.
   fn options(&self, _map: &MapContext) -> Vec<Element> {
      Vec::new()
   }

   /// A setting was changed.
   fn option_changed(&self, _map: &MapContext, _id: &str, _input: &Input) {}
}

/// What an overlay shows on a painted cell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CellMark {
   /// A tint over the cell.
   pub color: Option<Paint>,
   /// A short text in it.
   pub text: Option<String>,
}

/// Gives what an overlay shows on a cell with its attributes as they are stored.
pub type CellMarks<'a> = Box<dyn Fn(Cell, i64) -> CellMark + 'a>;

/// Something another area draws over a map's painted cells, in place of the attributes.
pub trait OverlayExtension {
   /// Its name in the chooser.
   fn title(&self) -> &str;

   /// Gets it ready for a drawing: what it looks up once for all cells. An error is shown with its title, and
   /// nothing is drawn.
   fn prepare<'a>(&'a self, map: &'a MapContext) -> Outcome<CellMarks<'a>>;
}

/// Text another area adds to the line about the cell under the mouse; the cell comes with its stored attributes.
pub type HoverText = Box<dyn Fn(&MapContext, Cell, i64) -> Outcome<Option<String>>>;

/// Everything the other areas add to a map page.
#[derive(Default)]
pub struct MapExtensions {
   /// Tools, in the order of the buttons.
   pub tools: Vec<Rc<dyn ToolExtension>>,
   /// Overlays, in the order of the chooser.
   pub overlays: Vec<Rc<dyn OverlayExtension>>,
   /// Hover texts, in the order they are joined.
   pub hover_texts: Vec<HoverText>,
}

impl MapExtensions {
   /// What the areas add for a game, in the order of their names: encounters, events, locations, objects, overrides, and the
   /// game's plugins.
   /// An area adds its own lines here; what its tool shares with its tab it keeps in [`Game::shared`].
   ///
   /// [`Game::shared`]: crate::studio::Game::shared
   pub fn of(game: &GameRef) -> Self {
      let mut extensions = map_contents::map_extensions(game);
      let MapExtensions {
         tools,
         overlays,
         hover_texts,
      } = plugins::map_extensions(game);
      extensions.tools.extend(tools);
      extensions.overlays.extend(overlays);
      extensions.hover_texts.extend(hover_texts);
      extensions
   }
}

/// Starts the button ids of the areas' tools.
pub(super) const TOOL_PREFIX: &str = "tool:";

/// Starts the ids of the chosen tool's settings.
pub(super) const OPTION_PREFIX: &str = "option:";

/// Key of the attributes in the overlay chooser.
const ATTRIBUTES_KEY: &str = "";

/// Findings listed under the map at most.
const SHOWN_FINDINGS: usize = 6;

/// The areas' tools and overlays on one map page: which are chosen, and what they found.
pub(super) struct ExtensionHost {
   extensions: MapExtensions,
   validators: Vec<Validator>,
   tool: cell::Cell<Option<usize>>,
   overlay: cell::Cell<Option<usize>>,
   /// What the validators found, with the documents' revisions they looked at.
   findings: RefCell<(String, String)>,
}

impl ExtensionHost {
   /// Holds what the areas add.
   pub fn new(extensions: MapExtensions, validators: &[Validator]) -> Self {
      Self {
         extensions,
         validators: validators.to_vec(),
         tool: cell::Cell::default(),
         overlay: cell::Cell::default(),
         findings: RefCell::default(),
      }
   }

   /// The area's tool that is chosen; none for one of the page's own.
   pub fn tool(&self) -> Option<&Rc<dyn ToolExtension>> {
      self.tool.get().and_then(|index| self.extensions.tools.get(index))
   }

   /// Chooses the tool a button is for. Tells whether it is one of an area.
   pub fn choose_tool(&self, button: &str) -> bool {
      let found = self
         .extensions
         .tools
         .iter()
         .position(|tool| tool_id(tool.as_ref()) == button);
      self.tool.set(found);
      found.is_some()
   }

   /// The tools' buttons.
   pub fn buttons(&self) -> Vec<Element> {
      let button = |(index, tool): (usize, &Rc<dyn ToolExtension>)| {
         Element::new(Kind::Toggle, tool_id(tool.as_ref()), tool.label())
            .with_tip(format!("{} (extension {})", tool.tip(), tool.area()))
            .with_value(self.tool.get() == Some(index))
      };
      self.extensions.tools.iter().enumerate().map(button).collect()
   }

   /// The chosen tool's settings.
   pub fn options(&self, map: &MapContext) -> Option<Element> {
      let mut options = self.tool()?.options(map);
      options.iter_mut().for_each(prefix_ids);
      (!options.is_empty()).then(|| Element::group(Kind::Row, "tool_options", options))
   }

   /// Passes a changed setting on; the id comes without its prefix.
   pub fn option_changed(&self, map: &MapContext, id: &str, input: &Input) {
      if let Some(tool) = self.tool() {
         tool.option_changed(map, id, input);
      }
   }

   /// Uses the chosen tool.
   pub fn apply(&self, map: &MapContext, cells: &[Cell]) {
      if let Some(tool) = self.tool()
         && let Err(problem) = tool.apply(map, cells)
      {
         map.show_status(format!("{}: {problem}", tool.label()));
      }
   }

   /// The chooser of what is drawn over the cells; nothing without an overlay to choose.
   pub fn overlay_choice(&self) -> Element {
      let titles = self.extensions.overlays.iter().map(|overlay| overlay.title());
      let options = titles
         .enumerate()
         .map(|(index, title)| (index.to_string(), title));
      let attributes = (ATTRIBUTES_KEY.to_string(), "Attributes");
      let chosen = self
         .overlay
         .get()
         .map_or(ATTRIBUTES_KEY.to_string(), |index| index.to_string());
      Element::choice("overlay", "Overlay", chosen, [attributes].into_iter().chain(options)).with_tip(
         "What is drawn over painted cells: the attribute chosen on the attribute layer, or an extension's overlay",
      )
   }

   /// Chooses an overlay.
   pub fn choose_overlay(&self, key: &str) {
      let index = key.parse().ok();
      self
         .overlay
         .set(index.filter(|&index| index < self.extensions.overlays.len()));
   }

   /// The overlay drawn in place of the attributes.
   pub fn overlay(&self) -> Option<&Rc<dyn OverlayExtension>> {
      self
         .overlay
         .get()
         .and_then(|index| self.extensions.overlays.get(index))
   }

   /// What the areas say about a painted cell, each after a line.
   pub fn hover_text(&self, map: &MapContext, cell: Cell, attributes: i64) -> String {
      let mut text = String::new();

      for hover in &self.extensions.hover_texts {
         let said = hover(map, cell, attributes).unwrap_or_else(|problem| Some(format!("({problem})")));

         if let Some(said) = said.filter(|said| !said.is_empty()) {
            text += "  |  ";
            text += &said;
         }
      }

      text
   }

   /// The warnings and errors on the map, looked for again after a change of the world.
   pub fn findings(&self, map: &MapContext) -> String {
      let key = format!("{}|{}", map.map_name(), map.world().revisions());

      if self.findings.borrow().0 != key {
         let text = self.find(map);
         self.findings.replace((key, text));
      }

      self.findings.borrow().1.clone()
   }

   fn find(&self, map: &MapContext) -> String {
      let name = map.map_name();
      let found = map.world().diagnose_with(&self.validators, Some(name));
      let is_shown = |finding: &&Diagnostic| {
         finding.severity >= Severity::Warning && finding.map.as_ref().is_none_or(|on| on == name)
      };
      let shown: Vec<&Diagnostic> = found.iter().filter(is_shown).collect();
      let line = |finding: &&Diagnostic| {
         let severity = match finding.severity {
            Severity::Error => "Error",
            _ => "Warning",
         };
         format!("{severity}: {}", finding.message)
      };
      let mut lines: Vec<String> = shown.iter().take(SHOWN_FINDINGS).map(line).collect();

      if shown.len() > SHOWN_FINDINGS {
         lines.push(format!("... and {} more", shown.len() - SHOWN_FINDINGS));
      }

      lines.join("\n")
   }
}

fn tool_id(tool: &dyn ToolExtension) -> String {
   format!("{TOOL_PREFIX}{}/{}", tool.area(), tool.id())
}

fn prefix_ids(element: &mut Element) {
   element.id.insert_str(0, OPTION_PREFIX);
   element.children.iter_mut().for_each(prefix_ids);
}
