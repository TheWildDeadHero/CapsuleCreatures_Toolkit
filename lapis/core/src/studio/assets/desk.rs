//! What the Assets page's tabs do the same way: edits with what they say, questions, pictures, undo and saving.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::picture_view::{Hit, Over, PictureView};
use super::session::AssetSession;
use crate::assets::{AssetFiles, manifest};
use crate::compilers::PixelImage;
use crate::compilers::colors::Rgb;
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::Json;
use crate::studio::canvas::{Canvas, Draw, Pointer, Rect};
use crate::studio::form::{Element, Input, Kind, MenuItem, Row, Tone};
use crate::studio::page::{Answer, Ask, Page, SoundChange};

/// Width a list of assets starts with, in pixels.
pub const LIST_WIDTH: i32 = 260;

/// Where a tab keeps what it shares, says and shows.
pub struct Desk {
   /// The manifest and what belongs to it.
   pub session: Rc<AssetSession>,
   changes: u64,
   status: Option<String>,
   ask: Option<Ask>,
   views: BTreeMap<&'static str, PictureView>,
   /// The picture the window asks about now.
   front: &'static str,
}

impl Desk {
   /// A desk of a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      Self {
         session: Rc::clone(session),
         changes: 0,
         status: None,
         ask: None,
         views: BTreeMap::new(),
         front: "",
      }
   }

   /// Something shown changed.
   pub fn touch(&mut self) {
      self.changes += 1;
   }

   /// Grows with every change of the session and of what the tab shows.
   pub fn revision(&self) -> u64 {
      self.changes + self.session.revision()
   }

   /// Shows a line in the status bar.
   pub fn say(&mut self, line: impl Into<String>) {
      self.status = Some(line.into());
   }

   /// Asks a question.
   pub fn ask(&mut self, ask: Ask) {
      self.ask = Some(ask);
   }

   /// Asks for a key.
   pub fn ask_key(&mut self, id: &str, title: &str, key: &str) {
      self.ask(Ask::form(
         id,
         title,
         "OK",
         vec![Element::line("key", "Key:", key)],
      ));
   }

   /// Tells about something that failed.
   pub fn warn(&mut self, title: &str, problem: &str) {
      self.say(format!("{title}: {problem}"));
      self.ask(Ask::tell(title, problem));
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   /// Runs changes as one step of a document; a refusal is told.
   pub fn step<T>(
      &mut self,
      label: &str,
      document: &DocumentRef,
      changes: impl FnOnce() -> Outcome<T>,
   ) -> Option<T> {
      self.changes += 1;

      match document.step(label, changes) {
         Ok(result) => Some(result),
         Err(refused) => {
            self.warn(label, refused.message());
            None
         }
      }
   }

   /// Changes a document's data as one step; a refusal is told.
   pub fn edit_in<T>(
      &mut self,
      label: &str,
      document: &DocumentRef,
      change: impl FnOnce(&mut Json) -> Outcome<T>,
   ) -> Option<T> {
      self.step(label, document, || document.edit(label, change))
   }

   /// Changes the manifest as one step; a refusal is told.
   pub fn edit<T>(
      &mut self,
      label: &str,
      change: impl FnOnce(&mut Json, &AssetFiles) -> Outcome<T>,
   ) -> Option<T> {
      let document = Rc::clone(&self.session.document);
      let files = AssetFiles::of(&document);
      self.edit_in(label, &document, |data| change(data, &files))
   }

   /// Gives an asset another key. Tells whether it has it now.
   pub fn rename(&mut self, label: &str, old: &str, new: &str) -> bool {
      self
         .edit(label, |data, _| manifest::rename(data, old, new))
         .is_some()
   }

   // -- pictures -----------------------------------------------------------------------------------------------------

   /// Shows a picture on one of the tab's canvases.
   pub fn show(&mut self, id: &'static str, image: Option<PixelImage>, zoom: usize) {
      self.views.entry(id).or_default().show(image, zoom);
   }

   /// Shows an area of one color on one of the tab's canvases, to draw things on.
   pub fn show_area(&mut self, id: &'static str, size: (usize, usize), color: Rgb) {
      self.views.entry(id).or_default().show_area(size, color);
   }

   /// Shows other things over a picture.
   pub fn show_over(&mut self, id: &'static str, over: Vec<Over>) {
      self.views.entry(id).or_default().show_over(over);
   }

   /// One of the tab's pictures.
   pub fn view(&self, id: &str) -> Option<&PictureView> {
      self.views.get(id)
   }
}

/// A tab of the Assets page. What every tab does the same way is in [`Tab`].
pub trait Panel {
   /// What the page calls it.
   fn id(&self) -> &'static str;

   /// What the user reads.
   fn title(&self) -> &'static str;

   /// Its desk.
   fn desk(&self) -> &Desk;

   /// Its desk, to change.
   fn desk_mut(&mut self) -> &mut Desk;

   /// Everything it shows.
   fn form(&self) -> Element;

   /// Takes what the user did with an element.
   fn input(&mut self, id: &str, input: Input);

   /// The elements of a question that follow what is filled in.
   fn ask_follows(&self, _id: &str, _filled: &Answer) -> Vec<Element> {
      Vec::new()
   }

   /// Takes the answer to a question.
   fn answer(&mut self, _id: &str, _answer: &Answer) {}

   /// Follows what changed: what is chosen may be gone, pictures are drawn anew.
   fn refresh(&mut self) {}

   /// The tab came to the front: other tabs and files may have changed what it shows.
   fn shown(&mut self) {
      self.refresh();
   }

   /// The document Undo and Redo act on.
   fn document(&self) -> Option<DocumentRef> {
      Some(Rc::clone(&self.desk().session.document))
   }

   /// The mouse did something on a picture.
   fn hit(&mut self, _view: &str, _hit: Hit) {}

   /// A key was pressed on a picture. Tells whether it was used.
   fn key(&mut self, _view: &str, _key: &str) -> bool {
      false
   }

   /// The menu of a right click on a row.
   fn row_menu(&self, _id: &str, _row: Option<&str>) -> Vec<MenuItem> {
      Vec::new()
   }

   /// Runs an entry of the menu of a row.
   fn menu_chosen(&mut self, _id: &str, _row: Option<&str>, _item: &str) {}

   /// The elements that only follow the mouse and time.
   fn hover_elements(&self) -> Vec<Element> {
      Vec::new()
   }

   /// Menus of the window while the tab is in front.
   fn menus(&self) -> Vec<MenuItem> {
      Vec::new()
   }

   /// Runs an entry of the tab's menus.
   fn command(&mut self, _id: &str) {}

   /// Where the cursor of a text is.
   fn cursor_moved(&mut self, _id: &str, _cursor: usize) {}

   /// Whether something plays.
   fn is_moving(&self) -> bool {
      false
   }

   /// Time passed.
   fn tick(&mut self, _now: u64) {}

   /// Another tab came to the front: what plays stops.
   fn hidden(&mut self) {}

   /// What happens to the sound since the last call.
   fn take_sound(&mut self) -> Option<SoundChange> {
      None
   }

   /// A text for the clipboard since the last call.
   fn take_copied(&mut self) -> Option<String> {
      None
   }
}

/// A panel as a page.
pub struct Tab<P>(pub P);

impl<P: Panel> Tab<P> {
   fn view(&self) -> Option<&PictureView> {
      let desk = self.0.desk();
      desk.views.get(desk.front)
   }

   fn view_mut(&mut self) -> Option<&mut PictureView> {
      let desk = self.0.desk_mut();
      desk.views.get_mut(desk.front)
   }
}

impl<P: Panel> Canvas for Tab<P> {
   fn size(&mut self, _view_width: f64) -> (f64, f64) {
      self.view().map(PictureView::size).unwrap_or_default()
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      match self.view() {
         Some(view) => view.sheet(use_sheet),
         None => use_sheet(&PixelImage::default(), 0),
      }
   }

   fn draw(&self, _region: Rect) -> Vec<Draw> {
      self.view().map(PictureView::draw).unwrap_or_default()
   }

   fn pointer(&mut self, event: Pointer) {
      let front = self.0.desk().front;

      if let Some(hit) = self.view_mut().and_then(|view| view.pointer(event)) {
         self.0.hit(front, hit);
      }
   }

   fn key(&mut self, key: &str) -> bool {
      let front = self.0.desk().front;
      self.0.key(front, key)
   }

   fn take_damage(&mut self) -> Option<Rect> {
      self.view_mut()?.take_damage()
   }
}

impl<P: Panel> Page for Tab<P> {
   fn id(&self) -> &str {
      self.0.id()
   }

   fn title(&self) -> &str {
      self.0.title()
   }

   fn revision(&self) -> u64 {
      self.0.desk().revision()
   }

   fn form(&self) -> Element {
      self.0.form()
   }

   fn hover_elements(&self) -> Vec<Element> {
      self.0.hover_elements()
   }

   fn input(&mut self, id: &str, input: Input) {
      self.0.desk_mut().touch();
      self.0.input(id, input);
      self.0.refresh();
   }

   fn row_menu(&self, id: &str, row: Option<&str>) -> Vec<MenuItem> {
      self.0.row_menu(id, row)
   }

   fn menu_chosen(&mut self, id: &str, row: Option<&str>, item: &str) {
      self.0.desk_mut().touch();
      self.0.menu_chosen(id, row, item);
      self.0.refresh();
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      let desk = self.0.desk_mut();
      let front = desk.views.keys().find(|view| **view == id).copied()?;
      desk.front = front;
      Some(self)
   }

   fn take_ask(&mut self) -> Option<Ask> {
      self.0.desk_mut().ask.take()
   }

   fn ask_follows(&self, id: &str, filled: &Answer) -> Vec<Element> {
      self.0.ask_follows(id, filled)
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.0.desk_mut().touch();
      self.0.answer(id, answer);
      self.0.refresh();
   }

   fn take_status(&mut self) -> Option<String> {
      self.0.desk_mut().status.take()
   }

   fn shown(&mut self) {
      self.0.desk_mut().touch();
      self.0.shown();
   }

   fn hidden(&mut self) {
      self.0.hidden();
   }

   fn menus(&self) -> Vec<MenuItem> {
      self.0.menus()
   }

   fn command(&mut self, id: &str) {
      self.0.desk_mut().touch();
      self.0.command(id);
      self.0.refresh();
   }

   fn cursor_moved(&mut self, id: &str, cursor: usize) {
      self.0.cursor_moved(id, cursor);
   }

   fn is_moving(&self) -> bool {
      self.0.is_moving()
   }

   fn tick(&mut self, now: u64) {
      self.0.tick(now);
   }

   fn take_sound(&mut self) -> Option<SoundChange> {
      self.0.take_sound()
   }

   fn take_copied(&mut self) -> Option<String> {
      self.0.take_copied()
   }

   fn is_dirty(&self) -> bool {
      self.0.desk().session.is_dirty()
   }

   fn undo_label(&self) -> Option<String> {
      self.0.document()?.undo_label()
   }

   fn redo_label(&self) -> Option<String> {
      self.0.document()?.redo_label()
   }

   fn undo(&mut self) {
      if let Some(document) = self.0.document() {
         document.undo();
      }

      self.0.desk_mut().touch();
      self.0.refresh();
   }

   fn redo(&mut self) {
      if let Some(document) = self.0.document() {
         document.redo();
      }

      self.0.desk_mut().touch();
      self.0.refresh();
   }

   fn save(&mut self) -> Outcome<()> {
      self.0.desk().session.save()
   }
}

// -- elements --------------------------------------------------------------------------------------------------------

/// The keys of the manifest's assets of a kind.
pub fn keys_of(session: &AssetSession, kind: &str) -> Vec<String> {
   let data = session.document.data();
   manifest::of_kind(&data, kind)
      .filter_map(|asset| asset.text("key").map(str::to_string))
      .collect()
}

/// The chosen key while it is still there, or the first.
pub fn still_there(chosen: Option<&str>, keys: &[String]) -> Option<String> {
   let is_chosen = |key: &&String| Some(key.as_str()) == chosen;
   keys.iter().find(is_chosen).or_else(|| keys.first()).cloned()
}

/// A list of assets by key; one that does not compile is marked with what is wrong.
pub fn asset_list(id: &str, chosen: Option<&str>, keys: &[String], session: &AssetSession) -> Element {
   let verdict = session.verdict();
   let rows = keys.iter().map(|key| match verdict.problem_of(key) {
      Some(problem) => Row::new(key, [key]).toned(Tone::Problem).with_tip(problem),
      None => Row::new(key, [key]),
   });
   Element::rows(id, chosen.unwrap_or_default(), rows.collect()).growing()
}

/// Buttons beside each other: id, text and help.
pub fn buttons<const N: usize>(id: &str, buttons: [(&str, &str, &str); N]) -> Element {
   let buttons = buttons.map(|(id, label, tip)| Element::button(id, label, tip));
   Element::group(Kind::Row, id, buttons.to_vec())
}

/// A canvas of a picture the tab shows.
pub fn picture(id: &'static str) -> Element {
   Element::new(Kind::Canvas, id, "")
}

/// A choice of texts. A value that is not offered is added, so it still shows.
pub fn choice_of<T: Into<String>>(
   id: &str,
   label: &str,
   value: &str,
   options: impl IntoIterator<Item = T>,
) -> Element {
   let mut options: Vec<String> = options.into_iter().map(Into::into).collect();

   if !value.is_empty() && !options.iter().any(|option| option == value) {
      options.push(value.to_string());
   }

   Element::choice(
      id,
      label,
      value,
      options.into_iter().map(|text| (text.clone(), text)),
   )
}

/// Text that says what is wrong, or that all is well.
pub fn state(id: &str, problem: Option<&str>, well: &str) -> Element {
   match problem {
      Some(problem) => Element::problem(id, problem),
      None => Element::text(id, well),
   }
}
