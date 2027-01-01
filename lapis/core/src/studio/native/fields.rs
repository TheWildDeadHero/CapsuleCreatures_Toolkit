//! Turns rows of fields into the lines of a form. The Python editor puts short fields beside each other; desktops put
//! each below the other, its name at the side, and give fields that belong together a title.

use crate::studio::form::{Element, Kind};

/// Names that only tell two halves of one value apart.
const HALVES: [&str; 6] = ["to", "x", "y", "cap", "lo", "hi"];

/// Most letters of a title or a remark that stands beside fields; a longer one gets its own line.
const MOST_LETTERS: usize = 48;

/// From this number of buttons on, they get a line without a field.
const MANY_BUTTONS: usize = 3;

/// From this number of fields on, those with names as short as a number stay beside each other, as a grid of values.
const GRID_FIELDS: usize = 4;
const GRID_NAME: usize = 3;

fn is_field(element: &Element) -> bool {
   matches!(
      element.kind,
      Kind::Choice | Kind::Number | Kind::Decimal | Kind::Line | Kind::Color | Kind::Slider | Kind::Check
   )
}

fn is_text(element: &Element) -> bool {
   matches!(element.kind, Kind::Text | Kind::Heading | Kind::Note)
}

fn is_short(element: &Element) -> bool {
   element.label.chars().count() <= MOST_LETTERS
}

/// Whether a text names what stands beside it: not one that is empty now, or that takes the room that is left.
fn is_name(element: &Element) -> bool {
   is_text(element) && is_short(element) && !element.label.is_empty() && !element.grows
}

/// Whether a field starts a line of its own.
fn starts_line(element: &Element) -> bool {
   is_field(element) && !element.label.is_empty() && !HALVES.contains(&element.label.as_str())
}

/// Whether a row is a grid of like values, such as a palette.
fn is_grid(row: &Element) -> bool {
   let fields = || row.children.iter().filter(|child| is_field(child));
   let short =
      |field: &Element| field.label.chars().count() <= GRID_NAME && !HALVES.contains(&field.label.as_str());
   let first = fields().next().map(|field| field.kind);
   row.children.iter().all(is_field)
      && fields().count() >= GRID_FIELDS
      && fields().all(|field| Some(field.kind) == first && short(field))
}

/// A line of a form: a name with one or more controls.
fn line(id: String, label: String, children: Vec<Element>) -> Element {
   let enabled = children.iter().any(|child| child.enabled);
   let tip = children
      .first()
      .map(|child| child.tip.clone())
      .unwrap_or_default();
   Element {
      label,
      enabled,
      tip,
      ..Element::group(Kind::Field, id, children)
   }
}

/// The lines for a row of fields; the row itself where it is no such row.
fn lines_of(mut row: Element) -> Vec<Element> {
   let fields = row.children.iter().filter(|child| is_field(child)).count();
   let holds_more = row.children.iter().any(|child| {
      !is_field(child) && !is_text(child) && !matches!(child.kind, Kind::Button | Kind::Toggle | Kind::Menu)
   });

   // The buttons and the slider of a playback stay together.
   let is_playback = row.children.iter().any(|child| child.kind == Kind::Slider)
      && row.children.iter().any(|child| child.kind == Kind::Button);
   let has_reading = row
      .children
      .first()
      .is_some_and(|first| is_text(first) && !is_name(first));

   if fields == 0 || holds_more || has_reading || is_playback || is_grid(&row) {
      return vec![row];
   }

   let has_title = row.children.first().is_some_and(is_name);
   let title = has_title.then(|| row.children.remove(0));
   let buttons = take_buttons(&mut row);
   let mut lines = lines_of_fields(row, title);
   lines.extend(buttons);
   lines
}

/// Takes the buttons at the end of a row that are too many for one line with a field, or that follow check boxes.
fn take_buttons(row: &mut Element) -> Option<Element> {
   let is_button = |child: &Element| child.kind == Kind::Button;
   let first = row
      .children
      .iter()
      .rposition(|child| !is_button(child))
      .map_or(0, |last| last + 1);
   let count = row.children.len() - first;
   let is_apart =
      count >= MANY_BUTTONS || (count > 0 && first > 0 && row.children[first - 1].kind == Kind::Check);
   is_apart.then(|| {
      let buttons = row.children.split_off(first);
      Element::group(Kind::Row, format!("{}.buttons", row.id), buttons)
   })
}

/// The lines for a row's fields, under its title.
fn lines_of_fields(row: Element, title: Option<Element>) -> Vec<Element> {
   let fields = row.children.iter().filter(|child| is_field(child)).count();
   let is_checks = row.children.iter().all(|child| child.kind == Kind::Check);

   if is_checks && (title.is_some() || fields > 1) {
      return match title {
         Some(title) => vec![line(title.id, title.label, row.children)],
         None => vec![row],
      };
   }

   // What belongs to one name.
   let mut groups: Vec<Vec<Element>> = vec![Vec::new()];
   let mut remarks = Vec::new();

   for child in row.children {
      if is_text(&child) && !is_short(&child) {
         remarks.push(child);
      } else if starts_line(&child) {
         groups.push(vec![child]);
      } else {
         groups
            .last_mut()
            .into_iter()
            .for_each(|group| group.push(child.clone()));
      }
   }

   let unnamed = groups.remove(0);
   let mut lines = Vec::new();
   let mut heading = None;

   match title {
      // The title names the fields without names; with named ones after them it is the title of all.
      Some(title) if groups.is_empty() => lines.push(line(title.id, title.label, unnamed)),
      Some(title) => {
         if !unnamed.is_empty() {
            lines.push(line(format!("{}.line", title.id), String::new(), unnamed));
         }

         heading = Some(title);
      }
      None if !unnamed.is_empty() => lines.push(line(format!("{}.line", row.id), String::new(), unnamed)),
      None => {}
   }

   for mut group in groups {
      if group.len() == 1 {
         lines.append(&mut group);
      } else {
         let label = std::mem::take(&mut group[0].label);
         lines.push(line(format!("{}.line", group[0].id), label, group));
      }
   }

   lines.append(&mut remarks);

   match heading {
      Some(title) => {
         let mut group = Element::group(Kind::Group, title.id, lines);
         group.label = title.label;
         vec![group]
      }
      None => lines,
   }
}

/// Gives a line without a name the short text above it.
fn name_lines(children: &mut Vec<Element>) {
   for at in (1..children.len()).rev() {
      let is_unnamed = children[at].kind == Kind::Field && children[at].label.is_empty();
      let above = &children[at - 1];

      if is_unnamed && above.kind == Kind::Text && is_name(above) {
         let name = children.remove(at - 1);
         children[at - 1].id = name.id;
         children[at - 1].label = name.label;
      }
   }
}

/// Turns the rows of fields in an element, here and inside, into lines.
pub fn tidy(element: &mut Element) {
   element.children.iter_mut().for_each(tidy);

   if matches!(element.kind, Kind::Column | Kind::Scroll | Kind::Section) {
      let children = std::mem::take(&mut element.children);
      element.children = children
         .into_iter()
         .flat_map(|child| {
            if child.kind == Kind::Row {
               lines_of(child)
            } else {
               vec![child]
            }
         })
         .collect();
      name_lines(&mut element.children);
   }
}
