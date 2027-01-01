//! What a page shows, as data. Each application turns the elements into its toolkit's own controls, so an editor is
//! written once and still looks and behaves like its desktop.

use std::rc::Rc;

use super::canvas::Paint;
use super::native::Role;
use crate::compilers::PixelImage;

/// What an [`Element`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
   /// Panes beside each other that the user can resize.
   Split,
   /// Elements below each other.
   Column,
   /// Elements beside each other; they wrap where there is no room.
   Row,
   /// Elements below each other, scrolled when they do not fit.
   Scroll,
   /// Elements under a header that opens and closes them.
   Section,
   /// Pages behind tabs; each child's label is its tab's title.
   Tabs,
   /// A title.
   Heading,
   /// Text that wraps.
   Text,
   /// Text that says what is wrong.
   Problem,
   /// Small text that explains what is beside it.
   Note,
   /// A button.
   Button,
   /// A button that stays down while its value is true.
   Toggle,
   /// A check box.
   Check,
   /// One of [`Element::choices`]; the value is the chosen key.
   Choice,
   /// A whole number between [`Element::lowest`] and [`Element::highest`].
   Number,
   /// A whole number between [`Element::lowest`] and [`Element::highest`], set with a slider.
   Slider,
   /// How much is done, in percent; without a value it only shows that something goes on.
   Progress,
   /// One line of text. With [`Element::choices`] it suggests them, and any other text can be typed too.
   Line,
   /// A line of text that filters what is below it.
   Search,
   /// Several lines of text.
   Lines,
   /// Source text with [`Element::marks`]; its new value comes shortly after the user stops typing.
   Code,
   /// A color as "#rrggbb".
   Color,
   /// [`Element::rows`] in a list, a tree (rows with a depth) or a table (rows with several cells); the value is the
   /// chosen row's key, or the chosen rows' with [`Element::many`]. Cells can be edited ([`Element::cells`]).
   Rows,
   /// A picture the page draws and that takes the mouse.
   Canvas,
   /// A number with [`Element::digits`] digits after the point. Its limits and its step count in the last digit: with
   /// two digits, 150 is 1.50. The value is the number as it is read, with a point.
   Decimal,
   /// A button that opens [`Element::items`]; the chosen one's id comes as its value.
   Menu,
   /// A line of a form in a desktop's own view: the label names the controls inside.
   Field,
   /// Lines of a form that belong together, under the label; only in a desktop's own view.
   Group,
}

/// One of the options of a [`Kind::Choice`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
   /// What the page calls it.
   pub key: String,
   /// What the user reads.
   pub label: String,
}

/// How the cells of a column of a [`Kind::Rows`] are changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CellForm {
   /// Not at all.
   #[default]
   Text,
   /// By typing.
   Edit,
   /// By a check box; the text is "true" or "false".
   Check,
   /// By picking an option; the text is the option's key.
   Choice(Vec<Choice>),
   /// By typing, with texts that are suggested. Any other text can be typed too.
   Suggest(Vec<String>),
}

/// How a part of a [`Kind::Code`] looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkStyle {
   /// A word of the language.
   Keyword,
   /// A name that is defined somewhere.
   Name,
   /// Text in quotes.
   Text,
   /// A number.
   Number,
   /// A comment.
   Comment,
   /// Something wrong; the mark's tip says what.
   Problem,
   /// Something to look at; the mark's tip says why.
   Warning,
}

/// A part of a [`Kind::Code`]'s text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
   /// Its first character's place, counted in characters.
   pub start: usize,
   /// Its characters.
   pub length: usize,
   /// How it looks.
   pub style: MarkStyle,
   /// What hovering shows.
   pub tip: String,
}

/// A line of a [`Kind::Code`] the page wants to be seen, or a row of a [`Kind::Rows`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reveal {
   /// The line, counted from 1 (0: nothing to show).
   pub line: usize,
   /// The place in the line the cursor goes to, counted from 1 (0: where the line starts).
   pub column: usize,
   /// Grows with every new request: each is followed once.
   pub request: u64,
}

/// Joins the keys of several chosen rows in a value; no key holds it.
pub const KEY_MARK: char = '\u{1E}';

/// A small picture in front of a row's text. The applications show it at its own size, sharp; a page enlarges what is
/// too small.
pub type Picture = Rc<PixelImage>;

/// A picture of the desktop's own icons in front of a row's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
   /// A folder that groups what is below it.
   Folder,
}

/// How a row's text looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
   /// As usual.
   #[default]
   Plain,
   /// Grayed: something that is only there by default, or not used.
   Faint,
   /// Something is wrong with it.
   Problem,
   /// Something to look at.
   Warning,
   /// It fits, or it passed.
   Good,
}

/// A line of a [`Kind::Rows`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
   /// What the page calls it.
   pub key: String,
   /// Its texts, one per column.
   pub cells: Vec<String>,
   /// Levels below the top; the rows under a row follow it with one level more.
   pub depth: usize,
   /// Whether the rows below it are shown.
   pub open: bool,
   /// Whether rows can be below it, now or later.
   pub is_group: bool,
   /// Its check box, if it has one.
   pub checked: Option<bool>,
   /// The desktop's icon in front of its first text.
   pub symbol: Option<Symbol>,
   /// The picture in front of its first text.
   pub picture: Option<Picture>,
   /// The color of a swatch in front of its first text.
   pub color: Option<Paint>,
   /// How its texts look.
   pub tone: Tone,
   /// How some of its texts look, by column, instead of the row's look: grayed for a cell that is only there by default.
   pub cell_tones: Vec<(usize, Tone)>,
   /// Whether its texts are bold: a heading of the rows below it.
   pub is_bold: bool,
   /// The parts of some of its texts that look different, by column.
   pub cell_marks: Vec<(usize, Vec<Mark>)>,
   /// The colors behind some of its cells, by column.
   pub shades: Vec<(usize, Paint)>,
   /// What hovering shows.
   pub tip: String,
   /// What hovering shows over some of its cells, by column, instead of the row's tip.
   pub cell_tips: Vec<(usize, String)>,
   /// How some of its cells are changed, by column, where that is not how the column's others are. With
   /// [`CellForm::Text`] the cell does not apply to this row: it is grayed.
   pub forms: Vec<(usize, CellForm)>,
}

/// A control, or a group of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
   /// What the page calls it; unique in the page.
   pub id: String,
   /// What it is.
   pub kind: Kind,
   /// What the user reads on or beside it.
   pub label: String,
   /// Longer help, shown on hovering.
   pub tip: String,
   /// Whether it can be used.
   pub enabled: bool,
   /// Whether it takes the room that is left.
   pub grows: bool,
   /// Its value as text: what was typed, the chosen key, the number, or "true" and "false".
   pub value: String,
   /// How a [`Kind::Text`] looks.
   pub tone: Tone,
   /// Whether a [`Kind::Text`] is bold.
   pub is_bold: bool,
   /// Whether a [`Kind::Line`] tells when Enter is pressed in it, and [`Kind::Lines`] when Ctrl+Enter is
   /// ([`Input::Enter`]).
   pub takes_enter: bool,
   /// What an empty field shows in gray: an example, or what being empty means.
   pub hint: String,
   /// Whether the value is only there by default: it is grayed until the user gives another one.
   pub is_default: bool,
   /// What a number shows instead of its lowest value, such as "none" or "auto" (empty: the number).
   pub lowest_text: String,
   /// What a number shows after its value, such as " ms".
   pub unit: String,
   /// A number's lowest value.
   pub lowest: i64,
   /// A number's highest value.
   pub highest: i64,
   /// By how much a number's arrows change it (0: by 1).
   pub step: i64,
   /// Digits after the point of a [`Kind::Decimal`].
   pub digits: u32,
   /// The entries of a [`Kind::Menu`]; in a desktop's own view the actions of a [`Kind::Rows`], each the press of a
   /// button.
   pub items: Vec<MenuItem>,
   /// What a button or a tool is for; only in a desktop's own view.
   pub role: Role,
   /// Width it starts with in a [`Kind::Split`], in pixels (0: what is left).
   pub width: i32,
   /// The options.
   pub choices: Vec<Choice>,
   /// The titles of the columns (none: no header).
   pub columns: Vec<String>,
   /// What hovering over the titles of the columns shows.
   pub column_tips: Vec<String>,
   /// Whether rows can be dropped between others ([`Input::DropBeside`]), not only onto them.
   pub drops_between: bool,
   /// The lines.
   pub rows: Vec<Row>,
   /// How each column's cells are changed; a column without an entry only shows text.
   pub cells: Vec<CellForm>,
   /// Whether several rows can be chosen at once.
   pub many: bool,
   /// The parts of a source text that look different.
   pub marks: Vec<Mark>,
   /// The line of a source text to bring into view.
   pub reveal: Reveal,
   /// Whether a [`Kind::Code`] is one line, such as an expression: as high as a [`Kind::Line`], without line numbers.
   pub is_single: bool,
   /// The elements inside.
   pub children: Vec<Element>,
}

impl Element {
   /// An element with everything but its kind and names left out.
   pub fn new(kind: Kind, id: impl Into<String>, label: impl Into<String>) -> Self {
      Self {
         id: id.into(),
         kind,
         label: label.into(),
         tip: String::new(),
         enabled: true,
         grows: false,
         value: String::new(),
         tone: Tone::default(),
         is_bold: false,
         takes_enter: false,
         hint: String::new(),
         is_default: false,
         lowest_text: String::new(),
         unit: String::new(),
         lowest: 0,
         highest: 0,
         step: 0,
         digits: 0,
         items: Vec::new(),
         role: Role::None,
         width: 0,
         choices: Vec::new(),
         columns: Vec::new(),
         column_tips: Vec::new(),
         drops_between: false,
         rows: Vec::new(),
         cells: Vec::new(),
         many: false,
         marks: Vec::new(),
         reveal: Reveal::default(),
         is_single: false,
         children: Vec::new(),
      }
   }

   /// A container.
   pub fn group(kind: Kind, id: impl Into<String>, children: Vec<Self>) -> Self {
      Self {
         children,
         ..Self::new(kind, id, "")
      }
   }

   /// A header that opens and closes the elements under it.
   pub fn section(id: impl Into<String>, label: impl Into<String>, open: bool, children: Vec<Self>) -> Self {
      Self {
         children,
         ..Self::new(Kind::Section, id, label)
      }
      .with_value(open)
   }

   /// A button.
   pub fn button(id: impl Into<String>, label: impl Into<String>, tip: impl Into<String>) -> Self {
      Self::new(Kind::Button, id, label).with_tip(tip)
   }

   /// A check box.
   pub fn check(id: impl Into<String>, label: impl Into<String>, value: bool) -> Self {
      Self::new(Kind::Check, id, label).with_value(value)
   }

   /// A whole number.
   pub fn number(
      id: impl Into<String>,
      label: impl Into<String>,
      value: i64,
      lowest: i64,
      highest: i64,
   ) -> Self {
      Self {
         lowest,
         highest,
         ..Self::new(Kind::Number, id, label)
      }
      .with_value(value)
   }

   /// A number with digits after the point, between two limits. Its arrows change the last digit but one by 1.
   pub fn decimal(
      id: impl Into<String>,
      label: impl Into<String>,
      value: f64,
      (lowest, highest): (f64, f64),
      digits: u32,
   ) -> Self {
      const BASE: i64 = 10;
      let last_digit = BASE.pow(digits) as f64;
      Self {
         lowest: (lowest * last_digit).round() as i64,
         highest: (highest * last_digit).round() as i64,
         step: if digits > 1 { BASE } else { 1 },
         digits,
         ..Self::new(Kind::Decimal, id, label)
      }
      .with_value(format!("{value:.0$}", digits as usize))
   }

   /// A button that opens a menu.
   pub fn menu(id: impl Into<String>, label: impl Into<String>, items: Vec<MenuItem>) -> Self {
      Self {
         items,
         ..Self::new(Kind::Menu, id, label)
      }
   }

   /// A line of text.
   pub fn line(id: impl Into<String>, label: impl Into<String>, value: impl Into<String>) -> Self {
      Self {
         value: value.into(),
         ..Self::new(Kind::Line, id, label)
      }
   }

   /// One of some options.
   pub fn choice<K: Into<String>, L: Into<String>>(
      id: impl Into<String>,
      label: impl Into<String>,
      value: impl Into<String>,
      options: impl IntoIterator<Item = (K, L)>,
   ) -> Self {
      let choices = options
         .into_iter()
         .map(|(key, label)| Choice {
            key: key.into(),
            label: label.into(),
         })
         .collect();
      Self {
         value: value.into(),
         choices,
         ..Self::new(Kind::Choice, id, label)
      }
   }

   /// Text that wraps.
   pub fn text(id: impl Into<String>, text: impl Into<String>) -> Self {
      Self::new(Kind::Text, id, text)
   }

   /// Small text that explains what is beside it.
   pub fn note(id: impl Into<String>, text: impl Into<String>) -> Self {
      Self::new(Kind::Note, id, text)
   }

   /// Text that says what is wrong.
   pub fn problem(id: impl Into<String>, text: impl Into<String>) -> Self {
      Self::new(Kind::Problem, id, text)
   }

   /// A title.
   pub fn heading(id: impl Into<String>, text: impl Into<String>) -> Self {
      Self::new(Kind::Heading, id, text)
   }

   /// A table: titles of the columns, how their cells are changed, and the lines.
   pub fn table<T: Into<String>>(
      id: impl Into<String>,
      chosen: impl Into<String>,
      columns: impl IntoIterator<Item = (T, CellForm)>,
      rows: Vec<Row>,
   ) -> Self {
      let (columns, cells) = columns
         .into_iter()
         .map(|(title, form)| (title.into(), form))
         .unzip();
      Self {
         columns,
         cells,
         ..Self::rows(id, chosen, rows)
      }
   }

   /// A list, tree or table.
   pub fn rows(id: impl Into<String>, chosen: impl Into<String>, rows: Vec<Row>) -> Self {
      Self {
         value: chosen.into(),
         rows,
         ..Self::new(Kind::Rows, id, "")
      }
   }

   /// The element with help for hovering.
   pub fn with_tip(mut self, tip: impl Into<String>) -> Self {
      self.tip = tip.into();
      self
   }

   /// The element showing something in gray while it is empty.
   pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
      self.hint = hint.into();
      self
   }

   /// The text looking different.
   pub fn toned(mut self, tone: Tone) -> Self {
      self.tone = tone;
      self
   }

   /// The text in bold.
   pub fn bold(mut self) -> Self {
      self.is_bold = true;
      self
   }

   /// The line telling when Enter is pressed in it, or the lines Ctrl+Enter.
   pub fn taking_enter(mut self) -> Self {
      self.takes_enter = true;
      self
   }

   /// The element, grayed if its value is only there by default.
   pub fn by_default(mut self, is_default: bool) -> Self {
      self.is_default = is_default;
      self
   }

   /// The number showing words instead of its lowest value.
   pub fn lowest_as(mut self, text: impl Into<String>) -> Self {
      self.lowest_text = text.into();
      self
   }

   /// The number whose arrows change it by more than 1.
   pub fn in_steps(mut self, step: i64) -> Self {
      self.step = step;
      self
   }

   /// The number with a unit after its value.
   pub fn in_unit(mut self, unit: impl Into<String>) -> Self {
      self.unit = unit.into();
      self
   }

   /// The table with help on the titles of its columns.
   pub fn with_column_tips<T: Into<String>>(mut self, tips: impl IntoIterator<Item = T>) -> Self {
      self.column_tips = tips.into_iter().map(Into::into).collect();
      self
   }

   /// The rows, taking drops between them too.
   pub fn dropping_between(mut self) -> Self {
      self.drops_between = true;
      self
   }

   /// The element with a value.
   pub fn with_value(mut self, value: impl ToString) -> Self {
      self.value = value.to_string();
      self
   }

   /// The element, usable or not.
   pub fn when(mut self, enabled: bool) -> Self {
      self.enabled = enabled;
      self
   }

   /// The element taking the room that is left.
   pub fn growing(mut self) -> Self {
      self.grows = true;
      self
   }

   /// Whether it takes height that is left: areas that scroll or are divided do, and groups of such elements. In a
   /// row [`Element::grows`] is about the width, so what holds the element has to ask this.
   pub fn fills_height(&self) -> bool {
      match self.kind {
         Kind::Split | Kind::Tabs | Kind::Scroll => true,
         Kind::Column | Kind::Row | Kind::Group | Kind::Field => self.children.iter().any(Self::fills_height),
         Kind::Section => self.value == true.to_string() && self.children.iter().any(Self::fills_height),
         Kind::Rows | Kind::Canvas | Kind::Code | Kind::Lines => self.grows,
         _ => false,
      }
   }

   /// The element with a starting width in a [`Kind::Split`].
   pub fn wide(mut self, width: i32) -> Self {
      self.width = width;
      self
   }

   /// The element with options to pick from or be suggested.
   pub fn suggesting<T: Into<String>>(mut self, options: impl IntoIterator<Item = T>) -> Self {
      let choice = |option: T| {
         let label: String = option.into();
         Choice {
            key: label.clone(),
            label,
         }
      };
      self.choices = options.into_iter().map(choice).collect();
      self
   }

   /// Every id in the element, here and inside, with a prefix put before it. The value of a [`Kind::Tabs`] names a
   /// child, so it gets the prefix too.
   pub fn prefixed(mut self, prefix: &str) -> Self {
      self.id.insert_str(0, prefix);

      if self.kind == Kind::Tabs {
         self.value.insert_str(0, prefix);
      }

      self.children = self
         .children
         .into_iter()
         .map(|child| child.prefixed(prefix))
         .collect();
      self
   }

   /// The element with an id, here or inside.
   pub fn find(&self, id: &str) -> Option<&Self> {
      if self.id == id {
         Some(self)
      } else {
         self.children.iter().find_map(|child| child.find(id))
      }
   }
}

impl Row {
   /// A line of a list or table.
   pub fn new<T: Into<String>>(key: impl Into<String>, cells: impl IntoIterator<Item = T>) -> Self {
      Self {
         key: key.into(),
         cells: cells.into_iter().map(Into::into).collect(),
         ..Self::default()
      }
   }

   /// The line, some levels below the top of a tree.
   pub fn below(mut self, depth: usize) -> Self {
      self.depth = depth;
      self
   }

   /// The line as one that others are below, shown or not.
   pub fn grouping(mut self, open: bool) -> Self {
      self.is_group = true;
      self.open = open;
      self
   }

   /// The line with one of the desktop's icons in front of its first text.
   pub fn with_symbol(mut self, symbol: Symbol) -> Self {
      self.symbol = Some(symbol);
      self
   }

   /// The line with a picture in front of its first text.
   pub fn pictured(mut self, picture: impl Into<Picture>) -> Self {
      self.picture = Some(picture.into());
      self
   }

   /// The line with a color swatch in front of its first text.
   pub fn colored(mut self, color: Paint) -> Self {
      self.color = Some(color);
      self
   }

   /// The line with its texts looking different.
   pub fn toned(mut self, tone: Tone) -> Self {
      self.tone = tone;
      self
   }

   /// The line with one of its texts looking different.
   pub fn with_cell_tone(mut self, column: usize, tone: Tone) -> Self {
      self.cell_tones.push((column, tone));
      self
   }

   /// The line in bold.
   pub fn bold(mut self) -> Self {
      self.is_bold = true;
      self
   }

   /// The line with parts of one of its texts looking different.
   pub fn with_cell_marks(mut self, column: usize, marks: Vec<Mark>) -> Self {
      self.cell_marks.push((column, marks));
      self
   }

   /// The line with a color behind one of its cells.
   pub fn shaded(mut self, column: usize, color: Paint) -> Self {
      self.shades.push((column, color));
      self
   }

   /// The line with help for hovering.
   pub fn with_tip(mut self, tip: impl Into<String>) -> Self {
      self.tip = tip.into();
      self
   }

   /// The line with help for hovering over one of its cells.
   pub fn with_cell_tip(mut self, column: usize, tip: impl Into<String>) -> Self {
      self.cell_tips.push((column, tip.into()));
      self
   }

   /// The line with a cell that is changed in another way than its column's others.
   pub fn with_cell_form(mut self, column: usize, form: CellForm) -> Self {
      self.forms.push((column, form));
      self
   }

   /// The line with a check box.
   pub fn ticked(mut self, checked: bool) -> Self {
      self.checked = Some(checked);
      self
   }
}

/// Where a row was dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
   /// Before the row.
   Above,
   /// After the row.
   Below,
}

/// What the user did with an element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
   /// Pressed a button.
   Press,
   /// Gave a new value: text, a number, a chosen key or a chosen row's key, or "true" and "false".
   Value(String),
   /// Pressed Enter in a line, or Ctrl+Enter in lines, that take it; what was typed came before it as a value.
   Enter,
   /// Ticked or cleared a row's check box.
   CheckRow(String, bool),
   /// Opened or closed a row.
   OpenRow(String, bool),
   /// Double-clicked a row or pressed Enter on it.
   ActivateRow(String),
   /// Dropped the first row onto the second (empty: beside the top rows).
   DropRow(String, String),
   /// Dropped the first row between others: above or below the second, at its level.
   DropBeside(String, String, Side),
   /// Changed a row's cell: the row, the column and the new text.
   EditCell(String, usize, String),
}

impl Input {
   /// The new value as text.
   pub fn text(&self) -> Option<&str> {
      match self {
         Self::Value(text) => Some(text),
         _ => None,
      }
   }

   /// The keys of the chosen rows, for rows that can be chosen together.
   pub fn keys(&self) -> Vec<String> {
      self
         .text()
         .map(|text| {
            text
               .split(KEY_MARK)
               .filter(|key| !key.is_empty())
               .map(str::to_string)
               .collect()
         })
         .unwrap_or_default()
   }

   /// The new value as a whole number.
   pub fn number(&self) -> Option<i64> {
      self.text()?.parse().ok()
   }

   /// The new value as true or false.
   pub fn flag(&self) -> bool {
      self.text() == Some("true")
   }
}

/// An entry of a menu.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuItem {
   /// What the page calls it (empty: a line between entries).
   pub id: String,
   /// What the user reads.
   pub label: String,
   /// What hovering shows, on a tool bar.
   pub tip: String,
   /// Its keys, as "Ctrl+Shift+S" (empty: none).
   pub shortcut: String,
   /// Whether it can be used.
   pub enabled: bool,
   /// Its check mark, for an entry that is switched on and off or is one of some choices.
   pub checked: Option<bool>,
   /// The entries of its submenu.
   pub items: Vec<MenuItem>,
   /// What it is for, where it is the action of a list.
   pub role: Role,
}

impl MenuItem {
   /// An entry without keys.
   pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
      Self {
         id: id.into(),
         label: label.into(),
         enabled: true,
         ..Self::default()
      }
   }

   /// An entry with keys, usable or not.
   pub fn command(id: impl Into<String>, label: impl Into<String>, shortcut: &str, enabled: bool) -> Self {
      Self {
         shortcut: shortcut.to_string(),
         enabled,
         ..Self::new(id, label)
      }
   }

   /// An entry that opens more entries.
   pub fn submenu(label: impl Into<String>, items: Vec<Self>) -> Self {
      Self {
         enabled: !items.is_empty(),
         items,
         ..Self::new("submenu", label)
      }
   }

   /// The entry with a check mark, set or not.
   pub fn marked(mut self, checked: bool) -> Self {
      self.checked = Some(checked);
      self
   }

   /// The entry with help for hovering.
   pub fn with_tip(mut self, tip: impl Into<String>) -> Self {
      self.tip = tip.into();
      self
   }

   /// The entry with others to choose from beside it, on a tool bar.
   pub fn with_items(mut self, items: Vec<Self>) -> Self {
      self.items = items;
      self
   }

   /// A line between entries.
   pub fn line() -> Self {
      Self::default()
   }
}
