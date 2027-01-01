//! The Studio's window as a QObject. Everything crosses as plain values: the interface asks for the form, the menus
//! and what a canvas draws, and passes on what the user does. The object says when to ask again.

mod convert;
mod studio;

use studio::{StudioState, read_launch};

/// What C++ sees.
#[cxx_qt::bridge(namespace = "lapis")]
pub mod ffi {
   unsafe extern "C++" {
      include!("cxx-qt-lib/qstring.h");
      /// Qt's text.
      #[namespace = ""]
      type QString = cxx_qt_lib::QString;
   }

   /// What an element is; see `studio_core::studio::Kind`.
   #[derive(Clone, Copy, Debug)]
   enum ElementKind {
      Split,
      Column,
      Row,
      Scroll,
      Section,
      Tabs,
      Heading,
      Text,
      Problem,
      Note,
      Button,
      Toggle,
      Check,
      Choice,
      Number,
      Slider,
      Progress,
      Line,
      Search,
      Lines,
      Code,
      Color,
      Rows,
      Canvas,
      Decimal,
      Menu,
      Field,
      Group,
   }

   /// What a button, a tool or an action is for; see `studio_core::studio::Role`.
   #[derive(Clone, Copy, Debug, PartialEq)]
   enum ActionRole {
      None,
      Add,
      Duplicate,
      Rename,
      Remove,
      Up,
      Down,
      Clear,
      Browse,
      Play,
      Stop,
      First,
      Previous,
      Next,
      Paint,
      Rectangle,
      Fill,
      Empty,
      Erase,
      Pick,
      Area,
      Event,
      Object,
      Override,
   }

   /// Where a pane stands; see `studio_core::studio::Dock`.
   #[derive(Clone, Copy, Debug, PartialEq)]
   enum PaneDock {
      Start,
      End,
      Bottom,
   }

   /// What a draw puts on the canvas; see `studio_core::studio::DrawKind`.
   #[derive(Clone, Copy, Debug)]
   enum DrawShape {
      Fill,
      Picture,
      Line,
      Frame,
      Dashes,
      Text,
   }

   /// What the mouse did; see `studio_core::studio::Pointer`.
   #[derive(Clone, Copy, Debug)]
   enum PointerAction {
      PressLeft,
      PressRight,
      Double,
      Move,
      Release,
      Leave,
      Cancel,
   }

   /// What a question looks like; see `studio_core::studio::AskKind`.
   #[derive(Clone, Copy, Debug)]
   enum QuestionKind {
      Form,
      OpenFile,
      SaveFile,
      Folder,
   }

   /// How a question was closed.
   #[derive(Clone, Copy, Debug)]
   enum Reply {
      Accept,
      Other,
      Cancel,
   }

   /// How to scroll after a canvas changed.
   #[derive(Clone, Copy, Debug)]
   enum ScrollKind {
      Stay,
      By,
      Scale,
   }

   /// A text with the name its page gives it: an option, or an element's value.
   #[derive(Clone, Debug, PartialEq)]
   struct Named {
      key: QString,
      text: QString,
   }

   /// A text in a list.
   #[derive(Clone, Debug, PartialEq)]
   struct Line {
      text: QString,
   }

   /// How the cells of a column are changed; see `studio_core::studio::CellForm`.
   #[derive(Clone, Copy, Debug)]
   enum CellKind {
      Text,
      Edit,
      Check,
      Choice,
      Suggest,
   }

   /// A column of a table.
   #[derive(Clone, Debug, PartialEq)]
   struct ColumnData {
      title: QString,
      tip: QString,
      kind: CellKind,
      choices: Vec<Named>,
   }

   /// How a part of a source text looks; see `studio_core::studio::MarkStyle`.
   #[derive(Clone, Copy, Debug)]
   enum MarkKind {
      Keyword,
      Name,
      Text,
      Number,
      Comment,
      Problem,
      Warning,
   }

   /// A part of a source text, by its place and length in UTF-16 units.
   #[derive(Clone, Debug, PartialEq)]
   struct MarkData {
      start: i32,
      length: i32,
      kind: MarkKind,
      tip: QString,
   }

   /// What can stand at the cursor of a source text.
   #[derive(Clone, Debug)]
   struct CompletionData {
      replaced: i32,
      words: Vec<Named>,
   }

   /// A sound to play, or silence.
   #[derive(Clone, Debug)]
   struct SoundData {
      is_change: bool,
      rate: i32,
      channels: i32,
      samples: Vec<i16>,
   }

   /// The desktop's icon in front of a row; see `studio_core::studio::Symbol`.
   #[derive(Clone, Copy, Debug)]
   enum RowSymbol {
      None,
      Folder,
   }

   /// How a row's text looks; see `studio_core::studio::Tone`.
   #[derive(Clone, Copy, Debug)]
   enum RowTone {
      Plain,
      Faint,
      Problem,
      Warning,
      Good,
   }

   /// How a cell's text looks, where that is not how its row's others look.
   #[derive(Clone, Copy, Debug, PartialEq)]
   struct ToneData {
      column: i32,
      tone: RowTone,
   }

   /// The parts of a cell's text that look different.
   #[derive(Clone, Debug, PartialEq)]
   struct CellMarks {
      column: i32,
      marks: Vec<MarkData>,
   }

   /// The color behind a cell.
   #[derive(Clone, Copy, Debug, PartialEq)]
   struct ShadeData {
      column: i32,
      paint: u32,
   }

   /// What hovering over a cell shows, instead of its row's tip.
   #[derive(Clone, Debug, PartialEq)]
   struct TipData {
      column: i32,
      text: QString,
   }

   /// How a cell is changed, where its column's others are changed in another way.
   #[derive(Clone, Debug, PartialEq)]
   struct CellFormData {
      column: i32,
      kind: CellKind,
      choices: Vec<Named>,
   }

   /// A line of a list, tree or table.
   #[derive(Clone, Debug, PartialEq)]
   struct RowData {
      key: QString,
      cells: Vec<Line>,
      depth: i32,
      open: bool,
      is_group: bool,
      has_check: bool,
      checked: bool,
      symbol: RowSymbol,
      /// The name of its picture for `row_picture` (0: none).
      picture: u64,
      has_color: bool,
      color: u32,
      tone: RowTone,
      cell_tones: Vec<ToneData>,
      is_bold: bool,
      cell_marks: Vec<CellMarks>,
      shades: Vec<ShadeData>,
      tip: QString,
      cell_tips: Vec<TipData>,
      forms: Vec<CellFormData>,
   }

   /// An element. A form is a list of them in which every element is followed by its `child_count` children, each
   /// with its own children.
   #[derive(Clone, Debug)]
   struct ElementData {
      id: QString,
      kind: ElementKind,
      label: QString,
      tip: QString,
      enabled: bool,
      grows: bool,
      fills_height: bool,
      is_single: bool,
      value: QString,
      tone: RowTone,
      is_bold: bool,
      /// Whether Enter in a line, or Ctrl+Enter in lines, is told with `enter`.
      takes_enter: bool,
      hint: QString,
      is_default: bool,
      lowest_text: QString,
      unit: QString,
      lowest: i64,
      /// By how much a number's arrows change it.
      step: i64,
      highest: i64,
      /// Digits after the point: a decimal's limits and step count in the last one.
      digits: i32,
      /// The entries of a menu button, or the actions of a list: each is the press of a button.
      items: Vec<MenuData>,
      role: ActionRole,
      width: i32,
      choices: Vec<Named>,
      columns: Vec<ColumnData>,
      rows: Vec<RowData>,
      many: bool,
      drops_between: bool,
      marks: Vec<MarkData>,
      reveal_line: i32,
      reveal_column: i32,
      reveal_request: u64,
      child_count: i32,
   }

   /// A menu entry, followed by the `child_count` entries of its submenu. Without an id it is a line.
   #[derive(Clone, Debug)]
   struct MenuData {
      id: QString,
      label: QString,
      tip: QString,
      shortcut: QString,
      enabled: bool,
      has_check: bool,
      checked: bool,
      child_count: i32,
      role: ActionRole,
   }

   /// An entry of the navigation list; see `studio_core::studio::Place`.
   #[derive(Clone, Debug)]
   struct PlaceData {
      id: QString,
      page: QString,
      title: QString,
      group: QString,
      tip: QString,
      is_part: bool,
      is_dirty: bool,
   }

   /// A pane at the side of a page; see `studio_core::studio::Pane`.
   #[derive(Clone, Debug)]
   struct PaneData {
      id: QString,
      title: QString,
      tip: QString,
      dock: PaneDock,
      width: i32,
      form: Vec<ElementData>,
   }

   /// A page taken apart for the desktop's own view; see `studio_core::studio::Layout`.
   #[derive(Clone, Debug)]
   struct LayoutData {
      help: QString,
      /// One row with every tool; empty where there are none.
      tools: Vec<ElementData>,
      panes: Vec<PaneData>,
      main: Vec<ElementData>,
      /// One row; empty where there is nothing.
      foot: Vec<ElementData>,
   }

   /// A page's names: the title tells with a star that it has unsaved changes, and the tip what is open in it.
   #[derive(Clone, Debug)]
   struct PageData {
      id: QString,
      title: QString,
      tip: QString,
   }

   /// What the program does after it read the command line: shows its window, or prints a text and ends.
   #[derive(Clone, Debug)]
   struct LaunchData {
      shows_window: bool,
      status: i32,
      text: QString,
   }

   /// A question; `id` is empty when there is none.
   #[derive(Clone, Debug)]
   struct QuestionData {
      id: QString,
      kind: QuestionKind,
      title: QString,
      elements: Vec<ElementData>,
      accept: QString,
      other: QString,
      patterns: Vec<Line>,
      many: bool,
      start: QString,
   }

   /// A place on a canvas.
   #[derive(Clone, Copy, Debug, Default, PartialEq)]
   struct Area {
      x: f64,
      y: f64,
      w: f64,
      h: f64,
   }

   /// One thing to draw.
   #[derive(Clone, Debug)]
   struct DrawData {
      shape: DrawShape,
      at: Area,
      source: Area,
      paint: u32,
      opacity: f64,
      text: QString,
   }

   /// The picture other pictures are cut from: RGBA, rows first.
   #[derive(Clone, Debug)]
   struct SheetData {
      w: i32,
      h: i32,
      rgba: Vec<u8>,
   }

   /// How to scroll: by pixels, or everything grew by the factor `x`.
   #[derive(Clone, Copy, Debug)]
   struct ScrollData {
      kind: ScrollKind,
      x: f64,
      y: f64,
   }

   extern "Rust" {
      /// Reads the words after the program's name on the command line.
      fn read_launch(program: &QString, words: Vec<Line>) -> LaunchData;
   }

   extern "RustQt" {
      /// The Studio's window.
      #[qobject]
      type Studio = super::StudioState;

      /// Something shown changed: the form, menus, title or a question.
      #[qsignal]
      fn changed(self: Pin<&mut Studio>);

      /// Only what follows the mouse changed.
      #[qsignal]
      fn hovered(self: Pin<&mut Studio>);

      /// Opens a game or a world at once.
      fn open(self: Pin<&mut Studio>, path: &QString);

      /// Opens what the command line names, and shows the page and the tab it asks for.
      fn launch(self: Pin<&mut Studio>, program: &QString, words: Vec<Line>);

      /// Opens a game or a world once unsaved changes are settled.
      fn request_open(self: Pin<&mut Studio>, path: &QString);

      /// Closes once unsaved changes are settled.
      fn request_close(self: Pin<&mut Studio>);

      /// Whether the window should close now.
      fn is_closed(self: &Studio) -> bool;

      /// Grows when another file was opened.
      fn opened(self: &Studio) -> u64;

      /// The window's title.
      fn title(self: &Studio) -> QString;

      /// The status line.
      fn status(self: &Studio) -> QString;

      /// The pages.
      fn pages(self: &Studio) -> Vec<PageData>;

      /// The index of the page in front.
      fn current_page(self: &Studio) -> i32;

      /// Brings a page to the front.
      fn show_page(self: Pin<&mut Studio>, index: i32);

      /// The form of the page in front.
      fn form(self: &Studio) -> Vec<ElementData>;

      /// The name of the view the user chose ("native" or "python"), which is the window's from then on; empty before
      /// the first choice.
      fn use_chosen_view(self: &Studio) -> QString;

      /// Remembers the view and shows the window in it.
      fn choose_view(self: Pin<&mut Studio>, view: &QString);

      /// The pages and their parts.
      fn places(self: &Studio) -> Vec<PlaceData>;

      /// The id of the place in front.
      fn place(self: &Studio) -> QString;

      /// Brings a place to the front.
      fn go_to(self: Pin<&mut Studio>, place: &QString);

      /// The page in front, taken apart for the desktop's own view.
      fn layout(self: &Studio) -> LayoutData;

      /// The elements that follow the mouse.
      fn hover_elements(self: &Studio) -> Vec<ElementData>;

      /// The menu bar.
      fn menus(self: &Studio) -> Vec<MenuData>;

      /// What stands on the tool bar beside the commands of files and editing. An entry with an id and others inside
      /// is a button with a menu beside it.
      fn tools(self: &Studio) -> Vec<MenuData>;

      /// The window came to the front: files another program changed are asked about.
      fn come_to_front(self: Pin<&mut Studio>);

      /// Runs an entry of the menu bar.
      fn command(self: Pin<&mut Studio>, id: &QString);

      /// A button was pressed.
      fn press(self: Pin<&mut Studio>, id: &QString);

      /// Enter was pressed in a line that takes it, or Ctrl+Enter in lines.
      fn enter(self: Pin<&mut Studio>, id: &QString);

      /// An element got a new value.
      fn set_value(self: Pin<&mut Studio>, id: &QString, value: &QString);

      /// A row's check box was ticked or cleared.
      fn check_row(self: Pin<&mut Studio>, id: &QString, row: &QString, checked: bool);

      /// A row was opened or closed.
      fn open_row(self: Pin<&mut Studio>, id: &QString, row: &QString, open: bool);

      /// A row was double-clicked.
      fn activate_row(self: Pin<&mut Studio>, id: &QString, row: &QString);

      /// A row was dropped onto another (empty: beside the top rows).
      fn drop_row(self: Pin<&mut Studio>, id: &QString, row: &QString, onto: &QString);

      /// A row was dropped between others: above or below another one.
      fn drop_beside(self: Pin<&mut Studio>, id: &QString, row: &QString, other: &QString, is_below: bool);

      /// A row's cell got a new text.
      fn edit_cell(self: Pin<&mut Studio>, id: &QString, row: &QString, column: i32, text: &QString);

      /// What can stand at the cursor of a source text, a number of UTF-16 units into it.
      fn complete(self: &Studio, id: &QString, text: &QString, cursor: i32) -> CompletionData;

      /// The cursor of a source text moved, to a number of UTF-16 units into it.
      fn cursor_moved(self: Pin<&mut Studio>, id: &QString, text: &QString, cursor: i32);

      /// Whether something moves by itself: then tick() is called many times a second.
      fn is_moving(self: &Studio) -> bool;

      /// Time passed: milliseconds since a fixed moment.
      fn tick(self: Pin<&mut Studio>, now: u64);

      /// What happens to the sound since the last call.
      fn take_sound(self: &Studio) -> SoundData;

      /// The sound could not be played.
      fn sound_failed(self: Pin<&mut Studio>, problem: &QString);

      /// The menu of a right click on a row (empty: beside the rows).
      fn row_menu(self: &Studio, id: &QString, row: &QString) -> Vec<MenuData>;

      /// Runs an entry of a row's menu.
      fn choose_row_menu(self: Pin<&mut Studio>, id: &QString, row: &QString, item: &QString);

      /// A row's picture, by the name the row gives it, for as long as the form shows it.
      fn row_picture(self: &Studio, name: u64) -> SheetData;

      /// The text for the clipboard since the last call, if any.
      fn take_copied(self: &Studio) -> Vec<Line>;

      /// A file or folder to open with the desktop's own program since the last call, if any.
      fn take_opened(self: &Studio) -> Vec<Line>;

      /// The question to show now; taken once.
      fn take_question(self: &Studio) -> QuestionData;

      /// The elements of a question that follow what is filled in, to show after every change of a value.
      fn question_follows(self: &Studio, id: &QString, values: Vec<Named>) -> Vec<ElementData>;

      /// The entries of the Help menu that are the Studio's own.
      fn help(self: &Studio) -> Vec<MenuData>;

      /// Whether it records what makes the window wait: then note_tick() is called every TICK_MS milliseconds and
      /// note_input() for what the user does.
      fn is_recording(self: &Studio) -> bool;

      /// What the report tells about the toolkit, the screens and the window, one line each.
      fn note_display(self: &Studio, lines: Vec<Line>);

      /// The window is there for the first time.
      fn note_shown(self: &Studio);

      /// The user did something to a control.
      fn note_input(self: &Studio, kind: &QString, control: &QString);

      /// The window answers.
      fn note_tick(self: &Studio);

      /// The window took a time for something, in milliseconds.
      fn note_call(self: &Studio, name: &QString, milliseconds: f64);

      /// Takes the answer to a question.
      fn answer(self: Pin<&mut Studio>, id: &QString, reply: Reply, values: Vec<Named>);

      /// A canvas's size in a view of a width (`w` and `h`).
      fn canvas_size(self: &Studio, id: &QString, view_width: f64) -> Area;

      /// Changes with a canvas's sheet.
      fn sheet_revision(self: &Studio, id: &QString) -> u64;

      /// A canvas's sheet.
      fn sheet(self: &Studio, id: &QString) -> SheetData;

      /// What to draw in a part of a canvas.
      fn draw(self: &Studio, id: &QString, region: Area) -> Vec<DrawData>;

      /// The mouse did something on a canvas.
      fn point(self: Pin<&mut Studio>, id: &QString, action: PointerAction, x: f64, y: f64);

      /// A key was pressed on a canvas, as "Ctrl+C". Tells whether the canvas used it.
      fn key(self: Pin<&mut Studio>, id: &QString, key: &QString) -> bool;

      /// Tells a canvas whether Shift is held, before the press it counts for.
      fn hold_shift(self: &Studio, id: &QString, held: bool);

      /// What a drag that leaves a canvas carries to others, as the picture beside the pointer; without a width the
      /// drag stays in the canvas.
      fn carried(self: Pin<&mut Studio>, id: &QString) -> SheetData;

      /// What another canvas carries is over a place of this one. Tells whether it can be dropped.
      fn carry_over(self: Pin<&mut Studio>, id: &QString, x: f64, y: f64) -> bool;

      /// What was over a canvas went on.
      fn carry_away(self: Pin<&mut Studio>, id: &QString);

      /// What another canvas carries is dropped at a place.
      fn drop_carried(self: Pin<&mut Studio>, id: &QString, x: f64, y: f64);

      /// The wheel turned with Ctrl held.
      fn zoom(self: Pin<&mut Studio>, id: &QString, step: i32);

      /// The part of a canvas to draw again; no width when nothing changed.
      fn take_damage(self: &Studio, id: &QString) -> Area;

      /// The part of a canvas to bring into view since the last call; no width when there is none.
      fn take_wanted(self: &Studio, id: &QString) -> Area;

      /// How to scroll a canvas since the last call.
      fn take_scroll(self: &Studio, id: &QString) -> ScrollData;
   }
}
