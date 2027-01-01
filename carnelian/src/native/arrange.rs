//! Puts the controls of a form into places as GNOME's own applications do: lines in boxed lists, a name at the start
//! of a line and its controls at the end.

use adw::prelude::*;
use studio_core::studio::{Element, Kind};

use super::columns::beside;
use super::icons::icon_in_form;
use crate::form_view::{NodeRef, detach, is_list_row};

/// Pixels between the controls of a line, and between the lists of a form.
const SPACING: i32 = 6;
const LIST_SPACING: i32 = 12;

/// Widest form, pixels: a field's name and its value stay near each other.
pub const FORM_WIDTH: i32 = 860;

/// From this number of numbers on, a list of them is divided into two.
const MANY_NUMBERS: usize = 6;

/// Letters a line's name is always given.
const NAME_LETTERS: i32 = 10;

/// Letters a short text field of a line asks for.
const ENTRY_LETTERS: i32 = 14;

/// Longest text that stands between controls, such as "x"; a longer one is a remark below the name.
const SIGN_LETTERS: usize = 3;

/// A line of a form: a name, remarks below it, and controls. The controls come with [`arrange_line`].
pub fn make_line() -> (adw::PreferencesRow, gtk::Box, gtk::Label) {
   let title = gtk::Label::builder()
      .xalign(0.0)
      .wrap(true)
      .width_chars(NAME_LETTERS)
      .css_classes(["title"])
      .build();
   let names = gtk::Box::builder()
      .orientation(gtk::Orientation::Vertical)
      .valign(gtk::Align::Center)
      .css_classes(["title"])
      .build();
   names.append(&title);
   let body = gtk::Box::builder()
      .spacing(LIST_SPACING)
      .css_classes(["header"])
      .build();
   body.append(&names);
   let row = adw::PreferencesRow::builder()
      .child(&body)
      .activatable(false)
      .focusable(false)
      .build();
   (row, body, title)
}

/// Whether an element tells something about its line.
fn is_remark(element: &Element) -> bool {
   matches!(element.kind, Kind::Text | Kind::Note) && element.label.chars().count() > SIGN_LETTERS
}

/// Puts the controls of a line into their places.
pub fn arrange_line(body: &gtk::Box, children: &[NodeRef], element: &Element) {
   let Some(names) = body.first_child().and_downcast::<gtk::Box>() else {
      return;
   };
   children.iter().for_each(|child| detach(&child.widget));

   // What is left was for another form of the line.
   while let Some(old) = names
      .last_child()
      .filter(|last| Some(last) != names.first_child().as_ref())
   {
      names.remove(&old);
   }

   if let Some(old) = names.next_sibling() {
      body.remove(&old);
   }

   let controls = adw::WrapBox::builder()
      .child_spacing(SPACING)
      .line_spacing(SPACING)
      .align(1.0)
      .valign(gtk::Align::Center)
      .hexpand(true)
      .css_classes(["controls"])
      .build();
   names.set_visible(!element.label.is_empty() || element.children.iter().any(is_remark));

   for (child, shown) in children.iter().zip(&element.children) {
      if is_remark(shown) {
         child.widget.add_css_class("subtitle");
         names.append(&child.widget);
      } else {
         child.widget.set_valign(gtk::Align::Center);

         if let Some(entry) = child.widget.downcast_ref::<gtk::Entry>().filter(|_| !shown.grows) {
            entry.set_max_width_chars(ENTRY_LETTERS);
         }

         // A button with an icon only changes the control before it.
         if shown.kind == Kind::Button && icon_in_form(shown).is_some() {
            child.widget.add_css_class("flat");
         }

         controls.append(&child.widget);
      }
   }

   controls.set_visible(controls.first_child().is_some());
   body.append(&controls);
}

/// Controls below each other: fields that follow each other make one boxed list, or two of short numbers.
pub fn arrange_form(body: &gtk::Box, children: &[NodeRef]) {
   body.set_spacing(LIST_SPACING);
   let mut next = body.first_child();

   while let Some(widget) = next {
      next = widget.next_sibling();
      let stays = children
         .iter()
         .any(|child| child.widget == widget && !is_list_row(&child.signature));

      if !stays {
         body.remove(&widget);
      }
   }

   let mut last: Option<gtk::Widget> = None;

   for part in children.chunk_by(|a, b| is_list_row(&a.signature) && is_list_row(&b.signature)) {
      let Some(first) = part.first() else {
         continue;
      };

      if is_list_row(&first.signature) {
         part.iter().for_each(|child| detach(&child.widget));
         let lists = boxed_lists(part);
         body.insert_child_after(&lists, last.as_ref());
         last = Some(lists);
         continue;
      }

      // A button is as wide as its text.
      if matches!(first.kind, Kind::Button | Kind::Menu | Kind::Toggle) {
         first.widget.set_halign(gtk::Align::Start);
      }

      if first.widget.parent().as_ref() == Some(body.upcast_ref()) {
         body.reorder_child_after(&first.widget, last.as_ref());
      } else {
         detach(&first.widget);
         body.insert_child_after(&first.widget, last.as_ref());
      }

      last = Some(first.widget.clone());
   }
}

/// The list for fields that follow each other.
fn boxed_lists(rows: &[NodeRef]) -> gtk::Widget {
   let is_numbers = rows
      .iter()
      .all(|row| matches!(row.kind, Kind::Number | Kind::Decimal));

   if is_numbers && rows.len() >= MANY_NUMBERS {
      let (first, second) = rows.split_at(rows.len().div_ceil(2));
      return beside(&boxed_list(first), &boxed_list(second)).upcast();
   }

   boxed_list(rows).upcast()
}

fn boxed_list(rows: &[NodeRef]) -> gtk::ListBox {
   let list = gtk::ListBox::builder()
      .selection_mode(gtk::SelectionMode::None)
      .valign(gtk::Align::Start)
      .css_classes(["boxed-list"])
      .build();
   rows.iter().for_each(|row| list.append(&row.widget));
   list
}

/// Whether a form needs the whole width: it is divided, or holds a picture that takes the room there is.
pub fn is_wide(form: &Element) -> bool {
   form.children.iter().any(|child| {
      let is_picture = child.kind == Kind::Canvas && child.grows;
      child.kind == Kind::Split || is_picture || is_wide(child)
   })
}
