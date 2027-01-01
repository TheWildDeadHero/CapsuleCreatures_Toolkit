//! What the Audio page's tabs do the same way: edits with what they say, questions, and files for other programs.

use std::path::PathBuf;
use std::rc::Rc;

use crate::audio::AudioManifest;
use crate::compilers::PixelImage;
use crate::error::Outcome;
use crate::studio::canvas::{Canvas, Draw, Pointer, Rect};
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask, Page, SoundChange};

/// Width a list of names starts with, in pixels.
pub const LIST_WIDTH: i32 = 230;

/// Where a tab keeps the manifest and what it has to say.
pub struct Desk {
   /// The manifest, which the tabs share.
   pub audio: Rc<AudioManifest>,
   changes: u64,
   status: Option<String>,
   ask: Option<Ask>,
   opened: Option<PathBuf>,
}

impl Desk {
   /// A desk for a tab.
   pub fn new(audio: &Rc<AudioManifest>) -> Self {
      Self {
         audio: Rc::clone(audio),
         changes: 0,
         status: None,
         ask: None,
         opened: None,
      }
   }

   /// Something shown changed.
   pub fn touch(&mut self) {
      self.changes += 1;
   }

   /// Shows a line in the status bar.
   pub fn say(&mut self, line: impl Into<String>) {
      self.status = Some(line.into());
   }

   /// Asks a question.
   pub fn ask(&mut self, ask: Ask) {
      self.ask = Some(ask);
   }

   /// Tells about something that failed.
   pub fn warn(&mut self, title: &str, problem: &str) {
      self.say(format!("{title}: {problem}"));
      self.ask(Ask::tell(title, problem));
   }

   /// Hands a file to the desktop's own program for it.
   pub fn open_outside(&mut self, path: PathBuf) {
      self.opened = Some(path);
   }

   /// Changes the manifest; a refusal is told.
   pub fn edit<T>(&mut self, label: &str, change: impl FnOnce(&AudioManifest) -> Outcome<T>) -> Option<T> {
      let audio = Rc::clone(&self.audio);

      match change(&audio) {
         Ok(result) => Some(result),
         Err(refused) => {
            self.warn(label, refused.message());
            None
         }
      }
   }
}

/// A tab of the Audio page.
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

   /// Takes the answer to a question.
   fn answer(&mut self, _id: &str, _answer: &Answer) {}

   /// Follows what changed: what is chosen may be gone, pictures are drawn anew.
   fn refresh(&mut self);

   /// One of its canvases.
   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas>;

   /// The same canvas, to draw it.
   fn canvas_to_draw(&self, id: &str) -> Option<&dyn Canvas>;

   /// The mouse did something on a canvas.
   fn canvas_used(&mut self, _id: &str) {}

   /// Whether something plays or renders.
   fn is_moving(&self) -> bool;

   /// Time passed.
   fn tick(&mut self, now: u64);

   /// Another tab came to the front: what plays stops.
   fn hidden(&mut self);

   /// What happens to the sound since the last call.
   fn take_sound(&mut self) -> Option<SoundChange>;

   /// The desktop could not play the sound.
   fn sound_failed(&mut self, problem: &str);
}

/// A tab as a page.
pub struct Tab<P> {
   panel: P,
   /// The canvas asked for last.
   canvas: String,
}

impl<P: Panel> Tab<P> {
   /// The page of a panel, showing what there is.
   pub fn new(mut panel: P) -> Self {
      panel.refresh();
      Self {
         panel,
         canvas: String::new(),
      }
   }

   fn view(&mut self) -> Option<&mut dyn Canvas> {
      self.panel.canvas(&self.canvas)
   }
}

impl<P: Panel> Canvas for Tab<P> {
   fn size(&mut self, view_width: f64) -> (f64, f64) {
      self.view().map(|view| view.size(view_width)).unwrap_or_default()
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&PixelImage::default(), 0);
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let view = self.panel.canvas_to_draw(&self.canvas);
      view.map(|view| view.draw(region)).unwrap_or_default()
   }

   fn hold_shift(&mut self, held: bool) {
      if let Some(view) = self.view() {
         view.hold_shift(held);
      }
   }

   fn pointer(&mut self, event: Pointer) {
      if let Some(view) = self.view() {
         view.pointer(event);
      }

      if matches!(event, Pointer::Press(..)) {
         let front = self.canvas.clone();
         self.panel.canvas_used(&front);
      }
   }

   fn zoom(&mut self, step: i32) {
      if let Some(view) = self.view() {
         view.zoom(step);
      }
   }

   fn take_damage(&mut self) -> Option<Rect> {
      self.view()?.take_damage()
   }
}

impl<P: Panel> Page for Tab<P> {
   fn id(&self) -> &str {
      self.panel.id()
   }

   fn title(&self) -> &str {
      self.panel.title()
   }

   fn revision(&self) -> u64 {
      let desk = self.panel.desk();
      desk.changes + desk.audio.document.revision()
   }

   fn form(&self) -> Element {
      self.panel.form()
   }

   fn input(&mut self, id: &str, input: Input) {
      self.panel.desk_mut().touch();
      self.panel.input(id, input);
      self.panel.refresh();
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      self.panel.canvas(id)?;
      self.canvas = id.to_string();
      Some(self)
   }

   fn take_ask(&mut self) -> Option<Ask> {
      self.panel.desk_mut().ask.take()
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.panel.desk_mut().touch();
      self.panel.answer(id, answer);
      self.panel.refresh();
   }

   fn take_status(&mut self) -> Option<String> {
      self.panel.desk_mut().status.take()
   }

   fn shown(&mut self) {
      self.panel.desk_mut().touch();
      self.panel.refresh();
   }

   fn hidden(&mut self) {
      self.panel.hidden();
   }

   fn is_moving(&self) -> bool {
      self.panel.is_moving()
   }

   fn tick(&mut self, now: u64) {
      self.panel.tick(now);
   }

   fn take_sound(&mut self) -> Option<SoundChange> {
      self.panel.take_sound()
   }

   fn sound_failed(&mut self, problem: &str) {
      self.panel.sound_failed(problem);
   }

   fn take_opened(&mut self) -> Option<PathBuf> {
      self.panel.desk_mut().opened.take()
   }

   fn is_dirty(&self) -> bool {
      self.panel.desk().audio.document.is_dirty()
   }

   fn undo_label(&self) -> Option<String> {
      self.panel.desk().audio.document.undo_label()
   }

   fn redo_label(&self) -> Option<String> {
      self.panel.desk().audio.document.redo_label()
   }

   fn undo(&mut self) {
      self.panel.desk().audio.document.undo();
      self.panel.desk_mut().touch();
      self.panel.refresh();
   }

   fn redo(&mut self) {
      self.panel.desk().audio.document.redo();
      self.panel.desk_mut().touch();
      self.panel.refresh();
   }

   fn save(&mut self) -> Outcome<()> {
      let document = &self.panel.desk().audio.document;
      if document.is_dirty() {
         document.save()
      } else {
         Ok(())
      }
   }
}

// -- elements --------------------------------------------------------------------------------------------------------

/// The chosen key while it is still there, or the first.
pub fn still_there(chosen: &str, keys: &[String]) -> String {
   let found = keys.iter().find(|key| *key == chosen);
   found.or_else(|| keys.first()).cloned().unwrap_or_default()
}

/// A list of keys.
pub fn key_list(id: &str, chosen: &str, keys: &[String]) -> Element {
   let rows = keys.iter().map(|key| Row::new(key, [key.as_str()]));
   Element::rows(id, chosen, rows.collect()).growing()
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

/// Elements beside each other.
pub fn row(id: &str, children: Vec<Element>) -> Element {
   Element::group(Kind::Row, id, children)
}

/// Elements below each other.
pub fn column(id: &str, children: Vec<Element>) -> Element {
   Element::group(Kind::Column, id, children)
}

/// A page behind a tab.
pub fn page(id: &str, title: &str, children: Vec<Element>) -> Element {
   let mut page = column(id, children).growing();
   page.label = title.to_string();
   page
}

/// A text of several lines to read.
pub fn reading(id: &str, lines: &[String]) -> Element {
   let rows = lines.iter().enumerate();
   let rows = rows.map(|(at, line)| Row::new(at.to_string(), [line.as_str()]));
   Element::rows(id, "", rows.collect()).growing()
}

/// A picture that the page draws.
pub fn picture(id: &str) -> Element {
   Element::new(Kind::Canvas, id, "").growing()
}
