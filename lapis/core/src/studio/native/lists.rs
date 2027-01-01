//! Turns the buttons below a list into the list's actions: an application shows them as icons with the list, in its
//! context menu and with keys.

use super::roles::{Role, list_role_of};
use crate::studio::form::{Element, Kind, MenuItem};

/// Whether an element is a button that does not stay down.
fn is_button(element: &Element) -> bool {
   matches!(element.kind, Kind::Button | Kind::Menu)
}

/// Whether an element only tells something: a list's buttons can be below it too.
fn is_remark(element: &Element) -> bool {
   matches!(element.kind, Kind::Text | Kind::Note | Kind::Problem)
}

/// The list that buttons below an element are for: itself, or the only list of the first pane inside.
fn list_in(element: &mut Element) -> Option<&mut Element> {
   match element.kind {
      Kind::Rows => Some(element),
      Kind::Split => list_in(element.children.first_mut()?),
      Kind::Column | Kind::Row => {
         let is_alone = element
            .children
            .iter()
            .filter(|child| child.kind == Kind::Rows || !child.children.is_empty())
            .count()
            == 1;
         element
            .children
            .iter_mut()
            .filter(|_| is_alone)
            .find(|child| child.kind == Kind::Rows)
      }
      _ => None,
   }
}

/// Takes the buttons that change a list's entries out of a row or a column. Beside fields only those that need none
/// are taken: what is added is made of the fields' values.
fn take_actions(from: &mut Element) -> Vec<MenuItem> {
   let has_fields = from
      .children
      .iter()
      .any(|child| !is_button(child) && !is_remark(child));
   let mut taken = Vec::new();

   from.children.retain(|child| {
      let role = list_role_of(&child.id, &child.label);
      let is_taken = child.kind == Kind::Button
         && role != Role::None
         && !(has_fields && matches!(role, Role::Add | Role::Duplicate));

      if is_taken {
         taken.push(MenuItem {
            id: child.id.clone(),
            label: child.label.clone(),
            tip: child.tip.clone(),
            enabled: child.enabled,
            role,
            ..MenuItem::default()
         });
      }

      !is_taken
   });
   taken
}

/// Puts rows of buttons inside a row into the row.
fn flatten(row: &mut Element) {
   let is_nested = |child: &Element| child.kind == Kind::Row && child.children.iter().all(is_button);

   if row.kind == Kind::Row && row.children.iter().any(is_nested) {
      let children = std::mem::take(&mut row.children);
      row.children = children
         .into_iter()
         .flat_map(|child| {
            if is_nested(&child) {
               child.children
            } else {
               vec![child]
            }
         })
         .collect();
   }
}

/// Gives every list in an element the actions of the buttons that belong to it.
pub fn attach(element: &mut Element) {
   element.children.iter_mut().for_each(attach);

   match element.kind {
      // A list with its buttons beside it.
      Kind::Row => {
         let mut actions = Vec::new();

         if element
            .children
            .iter()
            .filter(|child| child.kind == Kind::Rows)
            .count()
            == 1
         {
            for column in element
               .children
               .iter_mut()
               .filter(|child| child.kind == Kind::Column)
            {
               if column.children.iter().all(is_button) {
                  actions.extend(take_actions(column));
               }
            }
         }

         if !actions.is_empty() {
            let list = element.children.iter_mut().find(|child| child.kind == Kind::Rows);
            list.into_iter().for_each(|list| list.items.append(&mut actions));
            drop_empty(element);
         }
      }
      Kind::Column | Kind::Scroll | Kind::Section => {
         attach_below(element);
         drop_empty(element);
      }
      _ => {}
   }
}

/// The buttons that move an entry up and down, wherever they stand below the only list.
fn attach_moves(element: &mut Element) {
   let is_list = |child: &Element| child.kind == Kind::Rows;
   let is_for_entries = |child: &Element| {
      let moves = |own: &Element| matches!(list_role_of(&own.id, &own.label), Role::Up | Role::Down);
      child.kind == Kind::Row && child.children.iter().all(is_button) && child.children.iter().any(moves)
   };

   if element.children.iter().filter(|child| is_list(child)).count() != 1 {
      return;
   }

   let list = element.children.iter().position(is_list);
   let buttons = element.children.iter().position(is_for_entries);

   if let Some((list, buttons)) = list.zip(buttons).filter(|(list, buttons)| list < buttons) {
      let mut actions = take_actions(&mut element.children[buttons]);
      element.children[list].items.append(&mut actions);
   }
}

/// The buttons below each list, as far as nothing but remarks is between them.
fn attach_below(element: &mut Element) {
   let mut list: Option<usize> = None;
   let mut at = 0;

   while at < element.children.len() {
      let (above, rest) = element.children.split_at_mut(at);
      let child = &mut rest[0];
      flatten(child);
      // A text in front of buttons tells what else they are for.
      let is_named = child.children.first().is_some_and(is_remark);
      let is_row = child.kind == Kind::Row && !is_named && child.children.iter().any(is_button);
      let is_mixed = is_named || !child.children.iter().all(is_button);
      let is_single = is_button(child) && list_role_of(&child.id, &child.label) != Role::None;

      if list_in(child).is_some() {
         list = Some(at);
      } else if let Some(below) = list
         .and_then(|list| list_in(&mut above[list]))
         .filter(|_| is_row || is_single)
      {
         let mut actions = if is_row {
            take_actions(child)
         } else {
            let mut holder = Element::group(Kind::Row, "", vec![child.clone()]);
            let taken = take_actions(&mut holder);
            // An empty row goes away below.
            *child = Element::group(Kind::Row, child.id.clone(), holder.children);
            taken
         };
         below.items.append(&mut actions);

         // The fields beside buttons make something of their own; what follows belongs to it.
         if is_mixed {
            list = None;
         }
      } else if !is_remark(child) && !is_button(child) {
         list = None;
      }

      at += 1;
   }

   attach_moves(element);
}

fn drop_empty(element: &mut Element) {
   let is_empty =
      |child: &Element| matches!(child.kind, Kind::Row | Kind::Column) && child.children.is_empty();

   // A tab or a pane that has nothing to show now keeps its place.
   element
      .children
      .retain(|child| !is_empty(child) || child.grows || child.width > 0 || !child.label.is_empty());
}
