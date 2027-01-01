//! One cell of a list, tree or table: its text or control, and in the first column what stands before it.

use std::cell::{Cell, RefCell};

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, pango};
use studio_core::compilers::PixelImage;
use studio_core::compilers::pixel_image::RGBA_BYTES;
use studio_core::studio::{CellForm, Choice, Mark, MarkStyle, Row, Symbol, Tone};

use crate::code_view::color_of;
use crate::styles;
use crate::suggestions::Suggestions;

/// Pixels a row is moved in per level.
const INDENT: i32 = 12;

/// Pixels between a cell's parts.
const SPACING: i32 = 6;

/// Most letters a column makes room for at first.
const WIDEST_TEXT: i32 = 44;

/// Letters of a name in a tree that are always shown.
const MOST_KEPT: i32 = 22;

/// Letters of a text that are always shown: a table with more columns than it has room for scrolls.
const LEAST_TEXT: i32 = 12;

/// Letters an editable cell asks for at least.
const NARROWEST_EDIT: i32 = 6;

/// The value of what is on.
const TRUE: &str = "true";

/// What the user did in a cell.
pub enum CellAct {
   /// Opened or closed the row.
   Open,
   /// Ticked or cleared the row.
   Tick(bool),
   /// Gave the cell a new text.
   Edit(String),
   /// Began to change the cell.
   Begin,
}

/// What a cell shows.
enum Content {
   Text(gtk::Label),
   /// The editor, and the label in it that shows the text while nobody edits it.
   Edit(gtk::EditableLabel, Option<gtk::Label>),
   /// An editor with suggestions: both with their button, the editor and its label.
   Suggest(gtk::Box, gtk::EditableLabel, Option<gtk::Label>),
   Check(gtk::CheckButton),
   Choice(gtk::DropDown, Vec<Choice>),
}

/// What stands before the first cell's text.
struct Front {
   arrow: gtk::Button,
   tick: gtk::CheckButton,
   symbol: gtk::Image,
   picture: gtk::Picture,
   swatch: gtk::Box,
}

/// A cell's controls and the row they show.
struct Parts {
   column: usize,
   /// How the column's cells are changed, and how this one is now: a row can have a form of its own.
   usual: CellForm,
   form: CellForm,
   act: std::rc::Rc<dyn Fn(CellAct)>,
   front: Option<Front>,
   content: Content,
   row: Row,
}

mod imp {
   use super::*;

   /// The cell's state.
   #[derive(Default)]
   pub struct CellBox {
      pub(super) parts: RefCell<Option<Parts>>,
      /// True while the cell is being filled: its signals are not the user's.
      pub(super) is_filling: Cell<bool>,
      /// Whether it follows the desktop's light and dark.
      pub(super) follows_colors: Cell<bool>,
   }

   #[glib::object_subclass]
   impl ObjectSubclass for CellBox {
      const NAME: &'static str = "CarnelianCell";
      type Type = super::CellBox;
      type ParentType = gtk::Box;
   }

   impl ObjectImpl for CellBox {}
   impl WidgetImpl for CellBox {}
   impl BoxImpl for CellBox {}
}

glib::wrapper! {
   /// A cell.
   pub struct CellBox(ObjectSubclass<imp::CellBox>)
      @extends gtk::Box, gtk::Widget,
      @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

/// A picture as GTK draws it.
pub fn texture_of(image: &PixelImage) -> gdk::Texture {
   let bytes = glib::Bytes::from(&image.rgba);
   let (w, h) = (image.w as i32, image.h as i32);
   gdk::MemoryTexture::new(w, h, gdk::MemoryFormat::R8g8b8a8, &bytes, image.w * RGBA_BYTES).upcast()
}

/// The class of a tone; a plain text has none.
pub fn class_of(tone: Tone) -> Option<&'static str> {
   match tone {
      Tone::Plain => None,
      Tone::Faint => Some("dim-label"),
      Tone::Problem => Some("error"),
      Tone::Warning => Some("warning"),
      Tone::Good => Some("success"),
   }
}

impl Front {
   fn new(cell: &CellBox, act: &std::rc::Rc<dyn Fn(CellAct)>) -> Self {
      let arrow = gtk::Button::builder()
         .has_frame(false)
         .focusable(false)
         .css_classes(["flat"])
         .build();
      let opened = act.clone();
      arrow.connect_clicked(move |_| opened(CellAct::Open));
      let tick = gtk::CheckButton::new();
      let (ticked, weak) = (act.clone(), cell.downgrade());
      tick.connect_toggled(move |tick| {
         if weak.upgrade().is_some_and(|cell| !cell.imp().is_filling.get()) {
            ticked(CellAct::Tick(tick.is_active()));
         }
      });
      let front = Self {
         arrow,
         tick,
         symbol: gtk::Image::new(),
         picture: gtk::Picture::builder()
            .can_shrink(false)
            .valign(gtk::Align::Center)
            .build(),
         swatch: gtk::Box::builder().valign(gtk::Align::Center).build(),
      };
      cell.append(&front.arrow);
      cell.append(&front.tick);
      cell.append(&front.symbol);
      cell.append(&front.picture);
      cell.append(&front.swatch);
      front
   }

   fn fill(&self, row: &Row, old: &Row) {
      // What is below a group stands under its text: the arrow keeps its room there.
      self.arrow.set_visible(row.is_group || row.depth > 0);
      self.arrow.set_opacity(if row.is_group { 1.0 } else { 0.0 });
      self.arrow.set_can_target(row.is_group);
      self.arrow.set_icon_name(if row.open {
         "pan-down-symbolic"
      } else {
         "pan-end-symbolic"
      });
      self.tick.set_visible(row.checked.is_some());
      self.tick.set_active(row.checked == Some(true));
      self.symbol.set_visible(row.symbol.is_some());

      if row.symbol == Some(Symbol::Folder) {
         self.symbol.set_icon_name(Some("folder-symbolic"));
      }

      self.picture.set_visible(row.picture.is_some());

      if row.picture != old.picture {
         self
            .picture
            .set_paintable(row.picture.as_ref().map(|picture| texture_of(picture)).as_ref());
      }

      self.swatch.set_visible(row.color.is_some());

      if let Some(color) = row.color {
         self.swatch.set_css_classes(&["swatch", &styles::shade(color)]);
      }
   }
}

/// How parts of a text look. Marks count characters, Pango counts bytes.
fn attributes_of(text: &str, marks: &[Mark], is_bold: bool) -> Option<pango::AttrList> {
   if marks.is_empty() && !is_bold {
      return None;
   }

   let list = pango::AttrList::new();
   let place = |at: usize| {
      let found = text.char_indices().nth(at).map_or(text.len(), |(byte, _)| byte);
      u32::try_from(found).unwrap_or(u32::MAX)
   };

   if is_bold {
      list.insert(pango::AttrInt::new_weight(pango::Weight::Bold));
   }

   for mark in marks {
      let add = |mut attribute: pango::Attribute| {
         attribute.set_start_index(place(mark.start));
         attribute.set_end_index(place(mark.start + mark.length));
         list.insert(attribute);
      };

      match mark.style {
         MarkStyle::Keyword => add(pango::AttrInt::new_weight(pango::Weight::Bold).into()),
         MarkStyle::Comment => add(pango::AttrInt::new_style(pango::Style::Italic).into()),
         MarkStyle::Problem | MarkStyle::Warning => {
            add(pango::AttrInt::new_underline(pango::Underline::Error).into());
         }
         _ => {}
      }

      if let Ok(color) = pango::Color::parse(color_of(mark.style)) {
         let (red, green, blue) = (color.red(), color.green(), color.blue());

         add(match mark.style {
            MarkStyle::Problem | MarkStyle::Warning => {
               pango::AttrColor::new_underline_color(red, green, blue).into()
            }
            _ => pango::AttrColor::new_foreground(red, green, blue).into(),
         });
      }
   }

   Some(list)
}

/// The first part of a kind in a control.
fn part_of<T: IsA<gtk::Widget>>(widget: &gtk::Widget) -> Option<T> {
   let mut next = widget.first_child();

   while let Some(child) = next {
      let found = child.downcast_ref::<T>().cloned().or_else(|| part_of(&child));

      if found.is_some() {
         return found;
      }

      next = child.next_sibling();
   }

   None
}

/// An editor for a cell, and the label in it that shows the text while nobody edits it.
fn editor(
   act: std::rc::Rc<dyn Fn(CellAct)>,
   is_user: impl Fn() -> bool + 'static,
) -> (gtk::EditableLabel, Option<gtk::Label>) {
   let edit = gtk::EditableLabel::builder().hexpand(true).build();
   edit.set_max_width_chars(NARROWEST_EDIT);

   // While it is not edited, a label inside shows the text, cut off where the column ends. Neither it nor the
   // line that is typed in makes the column as wide as the text.
   // The editor has a menu with labels of its own beside the two.
   let inside = part_of::<gtk::Text>(edit.upcast_ref());

   if let Some(line) = &inside {
      line.set_propagate_text_width(false);
   }

   let stack = inside.and_then(|line| line.parent());

   let label = stack.and_then(|stack| part_of::<gtk::Label>(&stack));

   if let Some(label) = &label {
      label.set_ellipsize(pango::EllipsizeMode::End);
      label.set_max_width_chars(WIDEST_TEXT);
   }
   edit.connect_editing_notify(move |edit| {
      if !is_user() {
         return;
      }

      if edit.is_editing() {
         act(CellAct::Begin);
      } else {
         act(CellAct::Edit(edit.text().to_string()));
      }
   });

   // A click chooses the row, a double click begins the change. By itself the editor begins with the first
   // click, and loses the focus to the row with the second.
   if let Some(label) = &label {
      let controllers = label.observe_controllers();
      (0..controllers.n_items())
         .filter_map(|at| controllers.item(at).and_downcast::<gtk::GestureClick>())
         .collect::<Vec<_>>()
         .iter()
         .for_each(|click| label.remove_controller(click));
   }

   let click = gtk::GestureClick::builder()
      .button(gdk::BUTTON_PRIMARY)
      .propagation_phase(gtk::PropagationPhase::Capture)
      .build();
   let editor = edit.downgrade();
   click.connect_pressed(move |click, count, _, _| {
      if let Some(edit) = editor.upgrade().filter(|edit| count == 2 && !edit.is_editing()) {
         click.set_state(gtk::EventSequenceState::Claimed);
         edit.start_editing();
      }
   });
   edit.add_controller(click);
   (edit, label)
}

impl Content {
   fn new(cell: &CellBox, form: &CellForm, act: &std::rc::Rc<dyn Fn(CellAct)>) -> Self {
      let act = act.clone();
      let weak = cell.downgrade();
      let is_user = move || weak.upgrade().is_some_and(|cell| !cell.imp().is_filling.get());

      match form {
         CellForm::Text => {
            let label = gtk::Label::builder()
               .xalign(0.0)
               .ellipsize(pango::EllipsizeMode::End)
               .max_width_chars(WIDEST_TEXT)
               .hexpand(true)
               .build();
            Self::Text(label)
         }
         CellForm::Edit => {
            let (edit, label) = editor(act, is_user);
            Self::Edit(edit, label)
         }
         CellForm::Suggest(texts) => {
            let (edit, label) = editor(act, is_user);
            let choices: Vec<Choice> = texts
               .iter()
               .map(|text| Choice {
                  key: text.clone(),
                  label: text.clone(),
               })
               .collect();
            let chosen = edit.downgrade();
            let suggestions = Suggestions::new(&edit, move |_| {
               if let Some(edit) = chosen.upgrade() {
                  edit.stop_editing(true);
               }
            });
            suggestions.set_options(&choices);
            let pair = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            pair.append(&edit);
            pair.append(&suggestions.button);

            // The suggestions live as long as the cell does.
            pair.connect_destroy(move |_| {
               let _ = &suggestions;
            });
            Self::Suggest(pair, edit, label)
         }
         CellForm::Check => {
            let check = gtk::CheckButton::builder()
               .halign(gtk::Align::Start)
               .hexpand(true)
               .build();
            check.connect_toggled(move |check| {
               if is_user() {
                  act(CellAct::Edit(check.is_active().to_string()));
               }
            });
            Self::Check(check)
         }
         CellForm::Choice(choices) => {
            let labels: Vec<&str> = choices.iter().map(|choice| choice.label.as_str()).collect();
            let list = gtk::DropDown::from_strings(&labels);
            list.set_hexpand(true);
            let known = choices.clone();
            list.connect_selected_notify(move |list| {
               if let Some(choice) = known.get(list.selected() as usize).filter(|_| is_user()) {
                  act(CellAct::Edit(choice.key.clone()));
               }
            });
            Self::Choice(list, choices.clone())
         }
      }
   }

   fn widget(&self) -> &gtk::Widget {
      match self {
         Self::Text(label) => label.upcast_ref(),
         Self::Edit(edit, _) => edit.upcast_ref(),
         Self::Suggest(pair, ..) => pair.upcast_ref(),
         Self::Check(check) => check.upcast_ref(),
         Self::Choice(list, _) => list.upcast_ref(),
      }
   }

   /// The label that shows the text while nobody edits it.
   fn label(&self) -> Option<&gtk::Label> {
      match self {
         Self::Text(label) => Some(label),
         Self::Edit(_, label) | Self::Suggest(_, _, label) => label.as_ref(),
         Self::Check(_) | Self::Choice(..) => None,
      }
   }

   fn fill(&self, text: &str) {
      match self {
         Self::Text(label) => label.set_text(text),
         Self::Edit(edit, label) | Self::Suggest(_, edit, label) => {
            if edit.text() != text {
               edit.set_text(text);

               if let Some(label) = label {
                  label.set_width_chars((text.chars().count() as i32).min(LEAST_TEXT));
               }

               edit.set_max_width_chars((text.chars().count() as i32).clamp(NARROWEST_EDIT, WIDEST_TEXT));
            }
         }
         Self::Check(check) => check.set_active(text == TRUE),
         Self::Choice(list, choices) => {
            let at = choices.iter().position(|choice| choice.key == text);

            // A drop-down always shows one of its options, so a value that is none of them stands below them.
            if let Some(labels) = list.model().and_downcast::<gtk::StringList>() {
               let count = choices.len() as u32;
               let other: &[&str] = if at.is_none() { &[text] } else { &[] };
               labels.splice(count, labels.n_items() - count, other);
            }

            list.set_selected(at.unwrap_or(choices.len()) as u32);
         }
      }
   }
}

impl CellBox {
   /// Shows the row again when the desktop turns dark or light: the marks have other colors then.
   fn follow_colors(&self) {
      let cell = self;
      adw::StyleManager::default().connect_closure(
         "notify::dark",
         false,
         glib::closure_local!(
            #[watch]
            cell,
            move |_: adw::StyleManager, _: glib::ParamSpec| {
               let row = cell.imp().parts.borrow().as_ref().map(|parts| parts.row.clone());
               row.iter().for_each(|row| cell.fill(row));
            }
         ),
      );
   }

   /// A cell of a column; `act` takes what the user does.
   pub fn new(column: usize, form: &CellForm, act: impl Fn(CellAct) + 'static) -> Self {
      let cell: Self = glib::Object::new();
      cell.set_spacing(SPACING);
      cell.add_css_class("cell");
      let act: std::rc::Rc<dyn Fn(CellAct)> = std::rc::Rc::new(act);
      let front = (column == 0).then(|| Front::new(&cell, &act));
      let content = Content::new(&cell, form, &act);
      cell.append(content.widget());
      cell.imp().parts.replace(Some(Parts {
         column,
         usual: form.clone(),
         form: form.clone(),
         act,
         front,
         content,
         row: Row::default(),
      }));
      cell
   }

   /// Shows a row.
   pub fn fill(&self, row: &Row) {
      let imp = self.imp();
      let mut parts = imp.parts.borrow_mut();
      let Some(parts) = parts.as_mut() else {
         return;
      };
      imp.is_filling.set(true);
      let own = row.forms.iter().find(|(column, _)| *column == parts.column);
      let form = own.map_or(&parts.usual, |(_, form)| form);

      if *form != parts.form {
         let content = Content::new(self, form, &parts.act);
         self.remove(parts.content.widget());
         self.append(content.widget());
         parts.form = form.clone();
         parts.content = content;
      }

      if let Some(front) = &parts.front {
         self.set_margin_start(row.depth as i32 * INDENT);
         front.fill(row, &parts.row);

         // In a tree the names are what is looked for: the other columns get less room first.
         if let Content::Text(label) = &parts.content {
            let letters = row.cells.first().map_or(0, |text| text.chars().count());
            let is_tree = row.is_group || row.depth > 0;
            label.set_width_chars(if is_tree {
               (letters as i32).min(MOST_KEPT)
            } else {
               (letters as i32).min(LEAST_TEXT)
            });
         }
      }

      if let (None, Content::Text(label)) = (&parts.front, &parts.content) {
         let letters = row.cells.get(parts.column).map_or(0, |text| text.chars().count());
         label.set_width_chars((letters as i32).min(LEAST_TEXT));
      }

      parts
         .content
         .fill(row.cells.get(parts.column).map_or("", String::as_str));
      let shade = row.shades.iter().find(|(column, _)| *column == parts.column);
      let shade = shade.map(|(_, color)| styles::shade(*color));
      let classes: Vec<&str> = std::iter::once("cell").chain(shade.as_deref()).collect();
      self.set_css_classes(&classes);
      let widget = parts.content.widget();
      [Tone::Faint, Tone::Problem, Tone::Warning, Tone::Good]
         .into_iter()
         .filter_map(class_of)
         .for_each(|class| widget.remove_css_class(class));

      // A cell that does not apply to its row is grayed.
      let is_out_of_use = own.is_some_and(|(_, form)| *form == CellForm::Text);
      let toned = row.cell_tones.iter().find(|(column, _)| *column == parts.column);
      let tone = toned.map_or(row.tone, |(_, tone)| *tone);
      let tone = if is_out_of_use { Tone::Faint } else { tone };

      if let Some(class) = class_of(tone).filter(|_| shade.is_none()) {
         widget.add_css_class(class);
      }

      if let Some(label) = parts.content.label() {
         let text = row.cells.get(parts.column).map_or("", String::as_str);
         let marks = row.cell_marks.iter().find(|(column, _)| *column == parts.column);
         let marks = marks.map_or(&[][..], |(_, marks)| marks);
         label.set_attributes(attributes_of(text, marks, row.is_bold).as_ref());

         if !marks.is_empty() && !imp.follows_colors.replace(true) {
            self.follow_colors();
         }
      }

      // What may be cut off can be read on hovering.
      let text = row
         .cells
         .get(parts.column)
         .filter(|text| text.chars().count() > WIDEST_TEXT as usize);
      let own = row.cell_tips.iter().find(|(column, _)| *column == parts.column);
      let tip = own.map_or(&row.tip, |(_, tip)| tip);
      let tip = Some(tip).filter(|tip| !tip.is_empty()).or(text);
      self.set_tooltip_text(tip.map(String::as_str));
      parts.row = row.clone();
      imp.is_filling.set(false);
   }
}
