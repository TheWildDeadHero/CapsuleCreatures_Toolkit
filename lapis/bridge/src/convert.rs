//! Turns the core's values into the bridge's.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use studio_core::compilers::PixelImage;
use studio_core::studio as core;

use crate::ffi::{
   ActionRole, Area, CellFormData, CellKind, CellMarks, ColumnData, DrawData, DrawShape, ElementData,
   ElementKind, LayoutData, Line, MarkData, MarkKind, MenuData, Named, PaneData, PaneDock, PlaceData,
   QString, QuestionData, QuestionKind, RowData, RowSymbol, RowTone, ShadeData, SheetData, TipData, ToneData,
};

fn text(value: &str) -> QString {
   QString::from(value)
}

fn lines(values: &[String]) -> Vec<Line> {
   values.iter().map(|value| Line { text: text(value) }).collect()
}

fn count(items: usize) -> i32 {
   i32::try_from(items).unwrap_or(i32::MAX)
}

fn kind(value: core::Kind) -> ElementKind {
   match value {
      core::Kind::Split => ElementKind::Split,
      core::Kind::Column => ElementKind::Column,
      core::Kind::Row => ElementKind::Row,
      core::Kind::Scroll => ElementKind::Scroll,
      core::Kind::Section => ElementKind::Section,
      core::Kind::Tabs => ElementKind::Tabs,
      core::Kind::Heading => ElementKind::Heading,
      core::Kind::Text => ElementKind::Text,
      core::Kind::Problem => ElementKind::Problem,
      core::Kind::Note => ElementKind::Note,
      core::Kind::Button => ElementKind::Button,
      core::Kind::Toggle => ElementKind::Toggle,
      core::Kind::Check => ElementKind::Check,
      core::Kind::Choice => ElementKind::Choice,
      core::Kind::Number => ElementKind::Number,
      core::Kind::Slider => ElementKind::Slider,
      core::Kind::Progress => ElementKind::Progress,
      core::Kind::Line => ElementKind::Line,
      core::Kind::Search => ElementKind::Search,
      core::Kind::Lines => ElementKind::Lines,
      core::Kind::Code => ElementKind::Code,
      core::Kind::Color => ElementKind::Color,
      core::Kind::Rows => ElementKind::Rows,
      core::Kind::Canvas => ElementKind::Canvas,
      core::Kind::Decimal => ElementKind::Decimal,
      core::Kind::Menu => ElementKind::Menu,
      core::Kind::Field => ElementKind::Field,
      core::Kind::Group => ElementKind::Group,
   }
}

fn role(value: core::Role) -> ActionRole {
   match value {
      core::Role::None => ActionRole::None,
      core::Role::Add => ActionRole::Add,
      core::Role::Duplicate => ActionRole::Duplicate,
      core::Role::Rename => ActionRole::Rename,
      core::Role::Remove => ActionRole::Remove,
      core::Role::Up => ActionRole::Up,
      core::Role::Down => ActionRole::Down,
      core::Role::Clear => ActionRole::Clear,
      core::Role::Browse => ActionRole::Browse,
      core::Role::Play => ActionRole::Play,
      core::Role::Stop => ActionRole::Stop,
      core::Role::First => ActionRole::First,
      core::Role::Previous => ActionRole::Previous,
      core::Role::Next => ActionRole::Next,
      core::Role::Paint => ActionRole::Paint,
      core::Role::Rectangle => ActionRole::Rectangle,
      core::Role::Fill => ActionRole::Fill,
      core::Role::Empty => ActionRole::Empty,
      core::Role::Erase => ActionRole::Erase,
      core::Role::Pick => ActionRole::Pick,
      core::Role::Area => ActionRole::Area,
      core::Role::Event => ActionRole::Event,
      core::Role::Object => ActionRole::Object,
      core::Role::Override => ActionRole::Override,
   }
}

/// The navigation list.
pub fn places(values: &[core::Place]) -> Vec<PlaceData> {
   let place = |value: &core::Place| PlaceData {
      id: text(&value.id),
      page: text(&value.page),
      title: text(&value.title),
      group: text(&value.group),
      tip: text(&value.tip),
      is_part: value.is_part,
      is_dirty: value.is_dirty,
   };
   values.iter().map(place).collect()
}

/// A page taken apart; an empty one where there is none.
pub fn layout(value: Option<core::Layout>, pictures: &Pictures) -> LayoutData {
   let shown = |own: &core::Element| elements(std::slice::from_ref(own), pictures);
   let row = |id: &str, own: Vec<core::Element>| {
      if own.is_empty() {
         return Vec::new();
      }

      let mut row = core::Element::new(core::Kind::Row, id, "");
      row.children = own;
      shown(&row)
   };
   // Rows inside a row would wrap one by one.
   let tools = |own: Vec<core::Element>| {
      own.into_iter().flat_map(|tool| match tool.kind {
         core::Kind::Row => tool.children,
         _ => vec![tool],
      })
   };
   let pane = |own: &core::Pane| PaneData {
      id: text(&own.id),
      title: text(&own.title),
      tip: text(&own.tip),
      dock: match own.dock {
         core::Dock::Start => PaneDock::Start,
         core::Dock::End => PaneDock::End,
         core::Dock::Bottom => PaneDock::Bottom,
      },
      width: own.width,
      form: shown(&own.form),
   };

   match value {
      Some(value) => LayoutData {
         help: text(&value.help),
         tools: row("tools", tools(value.tools).collect()),
         panes: value.panes.iter().map(pane).collect(),
         main: shown(&value.main),
         foot: row("foot", value.foot),
      },
      None => LayoutData {
         help: QString::default(),
         tools: Vec::new(),
         panes: Vec::new(),
         main: Vec::new(),
         foot: Vec::new(),
      },
   }
}

/// The rows' pictures by the names C++ asks for them with. A picture keeps its name while the rows hold it.
#[derive(Default)]
pub struct Pictures {
   named: RefCell<HashMap<u64, core::Picture>>,
   names: RefCell<HashMap<*const PixelImage, u64>>,
   last: std::cell::Cell<u64>,
}

impl Pictures {
   fn name(&self, picture: &core::Picture) -> u64 {
      // The picture is kept here, so no other one can come to its address.
      *self
         .names
         .borrow_mut()
         .entry(Rc::as_ptr(picture))
         .or_insert_with(|| {
            let name = self.last.get() + 1;
            self.last.set(name);
            self.named.borrow_mut().insert(name, Rc::clone(picture));
            name
         })
   }

   /// Forgets the pictures nothing else holds any more. Call it before the rows are read again.
   pub fn tidy(&self) {
      self
         .named
         .borrow_mut()
         .retain(|_, picture| Rc::strong_count(picture) > 1);
      let named = self.named.borrow();
      self.names.borrow_mut().retain(|_, name| named.contains_key(name));
   }

   /// A picture by its name.
   pub fn get(&self, name: u64) -> SheetData {
      sheet(self.named.borrow().get(&name).map(Rc::as_ref))
   }
}

/// A picture for Qt; without a size when there is none.
pub fn sheet(image: Option<&PixelImage>) -> SheetData {
   match image {
      Some(image) => SheetData {
         w: count(image.w),
         h: count(image.h),
         rgba: image.rgba.clone(),
      },
      None => SheetData {
         w: 0,
         h: 0,
         rgba: Vec::new(),
      },
   }
}

fn tone(value: core::Tone) -> RowTone {
   match value {
      core::Tone::Plain => RowTone::Plain,
      core::Tone::Faint => RowTone::Faint,
      core::Tone::Problem => RowTone::Problem,
      core::Tone::Warning => RowTone::Warning,
      core::Tone::Good => RowTone::Good,
   }
}

fn row(value: &core::Row, pictures: &Pictures) -> RowData {
   let shades = value.shades.iter().map(|(column, paint)| ShadeData {
      column: count(*column),
      paint: paint.0,
   });
   RowData {
      key: text(&value.key),
      cells: lines(&value.cells),
      depth: count(value.depth),
      open: value.open,
      is_group: value.is_group,
      has_check: value.checked.is_some(),
      checked: value.checked == Some(true),
      symbol: match value.symbol {
         None => RowSymbol::None,
         Some(core::Symbol::Folder) => RowSymbol::Folder,
      },
      picture: value.picture.as_ref().map_or(0, |picture| pictures.name(picture)),
      has_color: value.color.is_some(),
      color: value.color.unwrap_or_default().0,
      tone: tone(value.tone),
      cell_tones: value
         .cell_tones
         .iter()
         .map(|(column, own)| ToneData {
            column: count(*column),
            tone: tone(*own),
         })
         .collect(),
      is_bold: value.is_bold,
      cell_marks: value
         .cell_marks
         .iter()
         .map(|(column, own)| CellMarks {
            column: count(*column),
            marks: marks(value.cells.get(*column).map_or("", String::as_str), own),
         })
         .collect(),
      shades: shades.collect(),
      tip: text(&value.tip),
      cell_tips: value
         .cell_tips
         .iter()
         .map(|(column, tip)| TipData {
            column: count(*column),
            text: text(tip),
         })
         .collect(),
      forms: value
         .forms
         .iter()
         .map(|(column, form)| {
            let (kind, choices) = cell_form(form);
            CellFormData {
               column: count(*column),
               kind,
               choices,
            }
         })
         .collect(),
   }
}

fn named(choices: &[core::Choice]) -> Vec<Named> {
   choices
      .iter()
      .map(|choice| Named {
         key: text(&choice.key),
         text: text(&choice.label),
      })
      .collect()
}

fn cell_form(form: &core::CellForm) -> (CellKind, Vec<Named>) {
   match form {
      core::CellForm::Text => (CellKind::Text, Vec::new()),
      core::CellForm::Edit => (CellKind::Edit, Vec::new()),
      core::CellForm::Check => (CellKind::Check, Vec::new()),
      core::CellForm::Choice(choices) => (CellKind::Choice, named(choices)),
      core::CellForm::Suggest(texts) => {
         let choice = |own: &String| Named {
            key: text(own),
            text: text(own),
         };
         (CellKind::Suggest, texts.iter().map(choice).collect())
      }
   }
}

fn column(title: &str, tip: Option<&String>, form: &core::CellForm) -> ColumnData {
   let (kind, choices) = cell_form(form);
   ColumnData {
      title: text(title),
      tip: text(tip.map_or("", String::as_str)),
      kind,
      choices,
   }
}

/// A source text's marks, counted as Qt counts: in UTF-16 units. They come in the text's order or not.
fn marks(source: &str, marks: &[core::Mark]) -> Vec<MarkData> {
   if marks.is_empty() {
      return Vec::new();
   }

   // Where each character starts, in units, and the end.
   let mut places = Vec::with_capacity(source.len() + 1);
   let mut at = 0;

   for c in source.chars() {
      places.push(at);
      at += c.len_utf16();
   }

   places.push(at);
   let place = |index: usize| count(places[index.min(places.len() - 1)]);
   let convert = |mark: &core::Mark| MarkData {
      start: place(mark.start),
      length: place(mark.start + mark.length) - place(mark.start),
      kind: match mark.style {
         core::MarkStyle::Keyword => MarkKind::Keyword,
         core::MarkStyle::Name => MarkKind::Name,
         core::MarkStyle::Text => MarkKind::Text,
         core::MarkStyle::Number => MarkKind::Number,
         core::MarkStyle::Comment => MarkKind::Comment,
         core::MarkStyle::Problem => MarkKind::Problem,
         core::MarkStyle::Warning => MarkKind::Warning,
      },
      tip: text(&mark.tip),
   };
   marks.iter().map(convert).collect()
}

/// How many characters are before a place that Qt counts in UTF-16 units.
pub fn characters_before(source: &str, units: i32) -> usize {
   let units = usize::try_from(units).unwrap_or_default();
   let mut passed = 0;
   let is_before = |c: &char| {
      let before = passed < units;
      passed += c.len_utf16();
      before
   };
   source.chars().take_while(is_before).count()
}

/// Adds an element and everything inside it.
fn add_element(element: &core::Element, pictures: &Pictures, out: &mut Vec<ElementData>) {
   let no_form = core::CellForm::Text;
   let columns = element.columns.iter().enumerate();
   let columns = columns.map(|(i, title)| {
      let form = element.cells.get(i).unwrap_or(&no_form);
      column(title, element.column_tips.get(i), form)
   });
   out.push(ElementData {
      id: text(&element.id),
      kind: kind(element.kind),
      label: text(&element.label),
      tip: text(&element.tip),
      enabled: element.enabled,
      grows: element.grows,
      fills_height: element.fills_height(),
      is_single: element.is_single,
      value: text(&element.value),
      tone: tone(element.tone),
      is_bold: element.is_bold,
      takes_enter: element.takes_enter,
      hint: text(&element.hint),
      is_default: element.is_default,
      lowest_text: text(&element.lowest_text),
      unit: text(&element.unit),
      lowest: element.lowest,
      step: element.step.max(1),
      highest: element.highest,
      digits: i32::try_from(element.digits).unwrap_or_default(),
      items: menus(&element.items),
      role: role(element.role),
      width: element.width,
      choices: named(&element.choices),
      columns: columns.collect(),
      rows: element.rows.iter().map(|line| row(line, pictures)).collect(),
      many: element.many,
      drops_between: element.drops_between,
      marks: marks(&element.value, &element.marks),
      reveal_line: count(element.reveal.line),
      reveal_column: count(element.reveal.column),
      reveal_request: element.reveal.request,
      child_count: count(element.children.len()),
   });

   for child in &element.children {
      add_element(child, pictures, out);
   }
}

/// Elements as the bridge's list.
pub fn elements(values: &[core::Element], pictures: &Pictures) -> Vec<ElementData> {
   let mut out = Vec::new();
   values
      .iter()
      .for_each(|element| add_element(element, pictures, &mut out));
   out
}

fn add_menu(item: &core::MenuItem, out: &mut Vec<MenuData>) {
   out.push(MenuData {
      id: text(&item.id),
      label: text(&item.label),
      tip: text(&item.tip),
      shortcut: text(&item.shortcut),
      enabled: item.enabled,
      has_check: item.checked.is_some(),
      checked: item.checked == Some(true),
      child_count: count(item.items.len()),
      role: role(item.role),
   });
   item.items.iter().for_each(|child| add_menu(child, out));
}

/// Menu entries as the bridge's list.
pub fn menus(items: &[core::MenuItem]) -> Vec<MenuData> {
   let mut out = Vec::new();
   items.iter().for_each(|item| add_menu(item, &mut out));
   out
}

/// A question, or one without an id.
pub fn question(ask: Option<core::Ask>, pictures: &Pictures) -> QuestionData {
   let ask = ask.unwrap_or_else(|| core::Ask::form("", "", "", Vec::new()));
   QuestionData {
      id: text(&ask.id),
      kind: match ask.kind {
         core::AskKind::Form => QuestionKind::Form,
         core::AskKind::OpenFile => QuestionKind::OpenFile,
         core::AskKind::SaveFile => QuestionKind::SaveFile,
         core::AskKind::Folder => QuestionKind::Folder,
      },
      title: text(&ask.title),
      elements: elements(&ask.elements, pictures),
      accept: text(&ask.accept),
      other: text(&ask.other),
      patterns: lines(&ask.patterns),
      many: ask.many,
      start: text(&ask.start),
   }
}

/// A place on a canvas.
pub fn area(value: core::Rect) -> Area {
   Area {
      x: value.x,
      y: value.y,
      w: value.w,
      h: value.h,
   }
}

/// A place on a canvas for the core.
pub fn rect(value: Area) -> core::Rect {
   core::Rect::new(value.x, value.y, value.w, value.h)
}

/// One thing to draw.
pub fn draw(value: &core::Draw) -> DrawData {
   DrawData {
      shape: match value.kind {
         core::DrawKind::Fill => DrawShape::Fill,
         core::DrawKind::Picture => DrawShape::Picture,
         core::DrawKind::Line => DrawShape::Line,
         core::DrawKind::Frame => DrawShape::Frame,
         core::DrawKind::Dashes => DrawShape::Dashes,
         core::DrawKind::Text => DrawShape::Text,
      },
      at: area(value.at),
      source: area(value.source),
      paint: value.paint.0,
      opacity: value.opacity,
      text: text(&value.text),
   }
}
