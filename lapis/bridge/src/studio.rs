//! The QObject's functions.

use std::cell::RefCell;
use std::path::PathBuf;
use std::pin::Pin;
use std::time::Duration;

use cxx_qt::CxxQtType;
use studio_core::studio::launch::{self, EXIT_USAGE, Wanted};
use studio_core::studio::{
   Answer, Button, Canvas, Input, Page, Pointer, Scroll, Settings, Side, SoundChange, StudioWindow, View,
};

use crate::convert::{self, Pictures};
use crate::ffi::{
   Area, CompletionData, DrawData, ElementData, LaunchData, LayoutData, Line, MenuData, Named, PageData,
   PlaceData, PointerAction, QString, QuestionData, Reply, ScrollData, ScrollKind, SheetData, SoundData,
   Studio,
};

/// The name the application keeps its choice of a view under.
const APPLICATION: &str = "lapis";

const MS_PER_SECOND: f64 = 1000.0;

/// What the QObject keeps.
pub struct StudioState {
   /// The window.
   window: RefCell<StudioWindow>,
   /// The pictures of the rows shown.
   pictures: Pictures,
}

impl Default for StudioState {
   fn default() -> Self {
      Self {
         window: RefCell::new(StudioWindow::with_settings(Settings::load())),
         pictures: Pictures::default(),
      }
   }
}

impl Studio {
   /// Changes the window and says so.
   fn change(self: Pin<&mut Self>, action: impl FnOnce(&mut StudioWindow)) {
      {
         let mut window = self.rust().window.borrow_mut();
         action(&mut window);
         window.follow_wishes();
      }

      self.changed();
   }

   /// Does something that often changes only what follows the mouse, and says what changed.
   fn watch<T>(self: Pin<&mut Self>, action: impl FnOnce(&Self) -> T) -> T {
      let shown = |studio: &Self| {
         let window = studio.rust().window.borrow();
         (
            window.current(),
            window.revision(),
            window.page().map_or(0, Page::revision),
         )
      };
      let before = shown(&self);
      let result = action(&self);
      self.rust().window.borrow_mut().follow_wishes();

      if shown(&self) == before {
         self.hovered();
      } else {
         self.changed();
      }

      result
   }

   fn input(self: Pin<&mut Self>, id: &QString, input: Input) {
      self.change(|window| window.input(&id.to_string(), input));
   }

   /// Uses a canvas of the page in front.
   fn with_canvas<T: Default>(&self, id: &QString, action: impl FnOnce(&mut dyn Canvas) -> T) -> T {
      let mut window = self.rust().window.borrow_mut();
      window.canvas(&id.to_string(), action).unwrap_or_default()
   }

   // -- the window ---------------------------------------------------------------------------------------------------

   pub(crate) fn open(self: Pin<&mut Self>, path: &QString) {
      self.change(|window| window.open(&PathBuf::from(path.to_string())));
   }

   pub(crate) fn launch(self: Pin<&mut Self>, program: &QString, words: Vec<Line>) {
      if let Wanted::Window(launch) = wanted(program, &words) {
         self.change(|window| window.launch(&launch));
      }
   }

   pub(crate) fn request_open(self: Pin<&mut Self>, path: &QString) {
      self.change(|window| window.request_open(&PathBuf::from(path.to_string())));
   }

   pub(crate) fn request_close(self: Pin<&mut Self>) {
      self.change(StudioWindow::request_close);
   }

   pub(crate) fn is_closed(&self) -> bool {
      self.rust().window.borrow().is_closed()
   }

   pub(crate) fn opened(&self) -> u64 {
      self.rust().window.borrow().opened()
   }

   pub(crate) fn title(&self) -> QString {
      QString::from(&self.rust().window.borrow().title())
   }

   pub(crate) fn status(&self) -> QString {
      QString::from(self.rust().window.borrow_mut().status())
   }

   pub(crate) fn pages(&self) -> Vec<PageData> {
      let window = self.rust().window.borrow();
      let names = |(index, page): (usize, &dyn Page)| {
         let label = window.page_label(index)?;
         Some(PageData {
            id: page.id().into(),
            title: label.title.into(),
            tip: label.tip.into(),
         })
      };
      window
         .pages()
         .iter()
         .map(Box::as_ref)
         .enumerate()
         .filter_map(names)
         .collect()
   }

   pub(crate) fn current_page(&self) -> i32 {
      self.rust().window.borrow().current() as i32
   }

   pub(crate) fn show_page(self: Pin<&mut Self>, index: i32) {
      self.change(|window| window.show_page(usize::try_from(index).unwrap_or_default()));
   }

   pub(crate) fn menus(&self) -> Vec<MenuData> {
      convert::menus(&self.rust().window.borrow().menus())
   }

   pub(crate) fn tools(&self) -> Vec<MenuData> {
      convert::menus(&self.rust().window.borrow().tools())
   }

   pub(crate) fn help(&self) -> Vec<MenuData> {
      convert::menus(&self.rust().window.borrow().help())
   }

   pub(crate) fn is_recording(&self) -> bool {
      self.rust().window.borrow().recorder().is_recording()
   }

   pub(crate) fn note_display(&self, lines: Vec<Line>) {
      let lines = lines.iter().map(|line| line.text.to_string()).collect();
      self.rust().window.borrow().recorder().set_display(lines);
   }

   pub(crate) fn note_shown(&self) {
      self.rust().window.borrow().recorder().shown();
   }

   pub(crate) fn note_input(&self, kind: &QString, control: &QString) {
      // What the user does while the window is busy comes after it.
      if let Ok(window) = self.rust().window.try_borrow() {
         window.recorder().did(&kind.to_string(), &control.to_string());
      }
   }

   pub(crate) fn note_tick(&self) {
      if let Ok(window) = self.rust().window.try_borrow() {
         window.recorder().ticked();
      }
   }

   pub(crate) fn note_call(&self, name: &QString, milliseconds: f64) {
      let took = Duration::from_secs_f64((milliseconds / MS_PER_SECOND).max(0.0));
      self
         .rust()
         .window
         .borrow()
         .recorder()
         .took(&name.to_string(), took);
   }

   pub(crate) fn come_to_front(self: Pin<&mut Self>) {
      self.change(StudioWindow::look_at_files);
   }

   pub(crate) fn command(self: Pin<&mut Self>, id: &QString) {
      self.change(|window| window.command(&id.to_string()));
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   pub(crate) fn form(&self) -> Vec<ElementData> {
      let form = self.rust().window.borrow().form();
      self.rust().pictures.tidy();
      form
         .map(|form| convert::elements(&[form], &self.rust().pictures))
         .unwrap_or_default()
   }

   pub(crate) fn use_chosen_view(&self) -> QString {
      let chosen = self.rust().window.borrow_mut().use_chosen_view(APPLICATION);
      QString::from(chosen.map_or("", View::key))
   }

   pub(crate) fn choose_view(self: Pin<&mut Self>, view: &QString) {
      if let Some(view) = View::named(&view.to_string()) {
         self.change(|window| window.choose_view(APPLICATION, view));
      }
   }

   pub(crate) fn places(&self) -> Vec<PlaceData> {
      convert::places(&self.rust().window.borrow().places())
   }

   pub(crate) fn place(&self) -> QString {
      QString::from(&self.rust().window.borrow().place())
   }

   pub(crate) fn go_to(self: Pin<&mut Self>, place: &QString) {
      self.change(|window| window.go_to(&place.to_string()));
   }

   pub(crate) fn layout(&self) -> LayoutData {
      let layout = self.rust().window.borrow().layout();
      self.rust().pictures.tidy();
      convert::layout(layout, &self.rust().pictures)
   }

   pub(crate) fn hover_elements(&self) -> Vec<ElementData> {
      let elements = self
         .rust()
         .window
         .borrow()
         .page()
         .map(Page::hover_elements)
         .unwrap_or_default();
      convert::elements(&elements, &self.rust().pictures)
   }

   pub(crate) fn press(self: Pin<&mut Self>, id: &QString) {
      self.input(id, Input::Press);
   }

   pub(crate) fn enter(self: Pin<&mut Self>, id: &QString) {
      self.input(id, Input::Enter);
   }

   pub(crate) fn set_value(self: Pin<&mut Self>, id: &QString, value: &QString) {
      self.input(id, Input::Value(value.to_string()));
   }

   pub(crate) fn check_row(self: Pin<&mut Self>, id: &QString, row: &QString, checked: bool) {
      self.input(id, Input::CheckRow(row.to_string(), checked));
   }

   pub(crate) fn open_row(self: Pin<&mut Self>, id: &QString, row: &QString, open: bool) {
      self.input(id, Input::OpenRow(row.to_string(), open));
   }

   pub(crate) fn activate_row(self: Pin<&mut Self>, id: &QString, row: &QString) {
      self.input(id, Input::ActivateRow(row.to_string()));
   }

   pub(crate) fn drop_row(self: Pin<&mut Self>, id: &QString, row: &QString, onto: &QString) {
      self.input(id, Input::DropRow(row.to_string(), onto.to_string()));
   }

   pub(crate) fn drop_beside(
      self: Pin<&mut Self>,
      id: &QString,
      row: &QString,
      other: &QString,
      is_below: bool,
   ) {
      let side = if is_below { Side::Below } else { Side::Above };
      self.input(id, Input::DropBeside(row.to_string(), other.to_string(), side));
   }

   pub(crate) fn edit_cell(self: Pin<&mut Self>, id: &QString, row: &QString, column: i32, text: &QString) {
      let column = usize::try_from(column).unwrap_or_default();
      self.input(id, Input::EditCell(row.to_string(), column, text.to_string()));
   }

   pub(crate) fn complete(&self, id: &QString, text: &QString, cursor: i32) -> CompletionData {
      let text = text.to_string();
      let characters = convert::characters_before(&text, cursor);
      let window = self.rust().window.borrow();
      let found = window
         .page()
         .map(|page| page.complete(&id.to_string(), &text, characters))
         .unwrap_or_default();
      let named = |(word, what): &(String, String)| Named {
         key: word.into(),
         text: what.into(),
      };
      CompletionData {
         replaced: i32::try_from(found.replaced).unwrap_or_default(),
         words: found.words.iter().map(named).collect(),
      }
   }

   // -- time and sound -----------------------------------------------------------------------------------------------

   pub(crate) fn is_moving(&self) -> bool {
      self.rust().window.borrow().is_moving()
   }

   pub(crate) fn tick(self: Pin<&mut Self>, now: u64) {
      self.watch(|studio| studio.rust().window.borrow_mut().tick(now));
   }

   pub(crate) fn cursor_moved(self: Pin<&mut Self>, id: &QString, text: &QString, cursor: i32) {
      let characters = convert::characters_before(&text.to_string(), cursor);
      self.watch(|studio| {
         let mut window = studio.rust().window.borrow_mut();

         if let Some(page) = window.page_mut() {
            page.cursor_moved(&id.to_string(), characters);
         }
      });
   }

   pub(crate) fn take_copied(&self) -> Vec<Line> {
      let copied = self.rust().window.borrow_mut().take_copied();
      copied.iter().map(|text| Line { text: text.into() }).collect()
   }

   pub(crate) fn take_opened(&self) -> Vec<Line> {
      let opened = self.rust().window.borrow_mut().take_opened();
      let line = |path: &std::path::PathBuf| Line {
         text: (&*path.to_string_lossy()).into(),
      };
      opened.iter().map(line).collect()
   }

   pub(crate) fn row_picture(&self, name: u64) -> SheetData {
      self.rust().pictures.get(name)
   }

   pub(crate) fn take_sound(&self) -> SoundData {
      let silence = SoundData {
         is_change: true,
         rate: 0,
         channels: 0,
         samples: Vec::new(),
      };

      match self.rust().window.borrow_mut().take_sound() {
         Some(SoundChange::Play(sound)) => SoundData {
            is_change: true,
            rate: i32::try_from(sound.rate).unwrap_or_default(),
            channels: i32::try_from(sound.channels).unwrap_or_default(),
            samples: sound.samples.to_vec(),
         },
         Some(SoundChange::Stop) => silence,
         None => SoundData {
            is_change: false,
            ..silence
         },
      }
   }

   pub(crate) fn sound_failed(self: Pin<&mut Self>, problem: &QString) {
      self.change(|window| window.sound_failed(&problem.to_string()));
   }

   pub(crate) fn row_menu(&self, id: &QString, row: &QString) -> Vec<MenuData> {
      let row = Some(row.to_string()).filter(|row| !row.is_empty());
      let window = self.rust().window.borrow();
      let items = window
         .page()
         .map(|page| page.row_menu(&id.to_string(), row.as_deref()));
      convert::menus(&items.unwrap_or_default())
   }

   pub(crate) fn choose_row_menu(self: Pin<&mut Self>, id: &QString, row: &QString, item: &QString) {
      let row = Some(row.to_string()).filter(|row| !row.is_empty());
      self.change(|window| {
         if let Some(page) = window.page_mut() {
            page.menu_chosen(&id.to_string(), row.as_deref(), &item.to_string());
         }
      });
   }

   // -- questions ----------------------------------------------------------------------------------------------------

   pub(crate) fn take_question(&self) -> QuestionData {
      convert::question(self.rust().window.borrow_mut().take_ask(), &self.rust().pictures)
   }

   pub(crate) fn question_follows(&self, id: &QString, values: Vec<Named>) -> Vec<ElementData> {
      let filled = accepted(&values);
      let mut follows = self.rust().window.borrow().ask_follows(&id.to_string(), &filled);

      // What the user filled in stays.
      for element in &mut follows {
         if let Some(value) = filled.value(&element.id) {
            element.value = value.to_string();
         }
      }

      convert::elements(&follows, &self.rust().pictures)
   }

   pub(crate) fn answer(self: Pin<&mut Self>, id: &QString, reply: Reply, values: Vec<Named>) {
      let answer = match reply {
         Reply::Accept => accepted(&values),
         Reply::Other => Answer::Other,
         _ => Answer::Cancel,
      };
      self.change(|window| window.answer(&id.to_string(), &answer));
   }

   // -- canvases -----------------------------------------------------------------------------------------------------

   pub(crate) fn canvas_size(&self, id: &QString, view_width: f64) -> Area {
      let (w, h) = self.with_canvas(id, |canvas| canvas.size(view_width));
      Area {
         w,
         h,
         ..Area::default()
      }
   }

   pub(crate) fn sheet_revision(&self, id: &QString) -> u64 {
      let mut found = 0;
      self.with_canvas(id, |canvas| canvas.sheet(&mut |_, revision| found = revision));
      found
   }

   pub(crate) fn sheet(&self, id: &QString) -> SheetData {
      let mut found = convert::sheet(None);
      self.with_canvas(id, |canvas| {
         canvas.sheet(&mut |image, _| found = convert::sheet(Some(image)));
      });
      found
   }

   pub(crate) fn draw(&self, id: &QString, region: Area) -> Vec<DrawData> {
      self.with_canvas(id, |canvas| {
         canvas
            .draw(convert::rect(region))
            .iter()
            .map(convert::draw)
            .collect()
      })
   }

   pub(crate) fn point(self: Pin<&mut Self>, id: &QString, action: PointerAction, x: f64, y: f64) {
      let event = match action {
         PointerAction::PressLeft => Pointer::Press(Button::Left, x, y),
         PointerAction::Double => Pointer::Double(x, y),
         PointerAction::PressRight => Pointer::Press(Button::Right, x, y),
         PointerAction::Move => Pointer::Move(x, y),
         PointerAction::Release => Pointer::Release,
         PointerAction::Leave => Pointer::Leave,
         _ => Pointer::Cancel,
      };
      self.watch(|studio| studio.with_canvas(id, |canvas| canvas.pointer(event)));
   }

   pub(crate) fn key(self: Pin<&mut Self>, id: &QString, key: &QString) -> bool {
      self.watch(|studio| studio.with_canvas(id, |canvas| canvas.key(&key.to_string())))
   }

   pub(crate) fn hold_shift(&self, id: &QString, held: bool) {
      self.with_canvas(id, |canvas| canvas.hold_shift(held));
   }

   pub(crate) fn carried(self: Pin<&mut Self>, id: &QString) -> SheetData {
      let picture = self.watch(|studio| studio.with_canvas(id, |canvas| canvas.carried()));
      convert::sheet(picture.as_ref())
   }

   pub(crate) fn carry_over(self: Pin<&mut Self>, id: &QString, x: f64, y: f64) -> bool {
      self.watch(|studio| studio.with_canvas(id, |canvas| canvas.carry_over(x, y)))
   }

   pub(crate) fn carry_away(self: Pin<&mut Self>, id: &QString) {
      self.watch(|studio| studio.with_canvas(id, |canvas| canvas.carry_away()));
   }

   pub(crate) fn drop_carried(self: Pin<&mut Self>, id: &QString, x: f64, y: f64) {
      self.watch(|studio| studio.with_canvas(id, |canvas| canvas.drop_carried(x, y)));
   }

   pub(crate) fn zoom(self: Pin<&mut Self>, id: &QString, step: i32) {
      self.with_canvas(id, |canvas| canvas.zoom(step));
      self.changed();
   }

   pub(crate) fn take_damage(&self, id: &QString) -> Area {
      self
         .with_canvas(id, |canvas| canvas.take_damage())
         .map(convert::area)
         .unwrap_or_default()
   }

   pub(crate) fn take_wanted(&self, id: &QString) -> Area {
      self
         .with_canvas(id, |canvas| canvas.take_wanted())
         .map(convert::area)
         .unwrap_or_default()
   }

   pub(crate) fn take_scroll(&self, id: &QString) -> ScrollData {
      match self.with_canvas(id, |canvas| canvas.take_scroll()) {
         None => ScrollData {
            kind: ScrollKind::Stay,
            x: 0.0,
            y: 0.0,
         },
         Some(Scroll::By(x, y)) => ScrollData {
            kind: ScrollKind::By,
            x,
            y,
         },
         Some(Scroll::Scale(factor)) => ScrollData {
            kind: ScrollKind::Scale,
            x: factor,
            y: factor,
         },
      }
   }
}

fn wanted(program: &QString, words: &[Line]) -> Wanted {
   let words: Vec<String> = words.iter().map(|word| word.text.to_string()).collect();
   launch::read(&program.to_string(), &words)
}

/// What to do for the words of the command line.
pub fn read_launch(program: &QString, words: Vec<Line>) -> LaunchData {
   let ending = |status: u8, text: String| LaunchData {
      shows_window: false,
      status: status.into(),
      text: text.into(),
   };

   match wanted(program, &words) {
      Wanted::Window(_) => LaunchData {
         shows_window: true,
         ..ending(0, String::new())
      },
      Wanted::Help(text) => ending(0, text),
      Wanted::Refused(text) => ending(EXIT_USAGE, text),
   }
}

/// An agreeing answer with what a question's controls hold.
fn accepted(values: &[Named]) -> Answer {
   Answer::Accept(
      values
         .iter()
         .map(|value| (value.key.to_string(), value.text.to_string()))
         .collect(),
   )
}
