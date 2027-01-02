//! A list, tree or table of the core's rows.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use studio_core::studio::{CellForm, Element, Input, KEY_MARK, MenuItem, Page, Role, Row, Side};

use crate::cells::{CellAct, CellBox};
use crate::studio::StudioRef;

/// Least and most height of a list that does not take the room that is left, pixels.
const LIST_HEIGHTS: (i32, i32) = (150, 260);

/// Share of a row's height at either end where a dragged row goes beside it, in a tree.
const DROP_EDGE: f64 = 0.3;

/// The action of a row's menu, with its group.
const MENU_ACTION: &str = "choose";
const MENU_GROUP: &str = "row";

/// Entries of the pages' own menus that take a row away.
const REMOVALS: [&str; 2] = ["delete", "remove"];

/// Place of a menu opened with the keys, from the start of its row, pixels.
const MENU_OFFSET: i32 = 24;

/// Before the place of an entry with a check mark in the name of its own action.
const CHECKED_ACTION: &str = "check-";

/// Makes menus of the core's entries. Those with a check mark get actions of their own, which hold the mark.
pub struct MenuMaker<'a> {
   /// The group of the actions.
   pub group: &'a str,
   /// The name of the action that takes an entry's id.
   pub action: &'a str,
   /// The entries with a check mark, in the order of their actions.
   pub checked: Vec<MenuItem>,
}

impl<'a> MenuMaker<'a> {
   /// A maker for a group's action.
   pub fn new(group: &'a str, action: &'a str) -> Self {
      Self {
         group,
         action,
         checked: Vec::new(),
      }
   }

   /// A menu.
   pub fn menu(&mut self, items: &[MenuItem]) -> gio::Menu {
      let menu = gio::Menu::new();

      // GNOME shows lines between sections instead of separators.
      for part in items.split(|item| item.id.is_empty()) {
         let section = gio::Menu::new();

         for item in part {
            if !item.items.is_empty() {
               section.append_submenu(Some(&item.label), &self.menu(&item.items));
               continue;
            }

            let entry = gio::MenuItem::new(Some(&item.label), None);

            if item.checked.is_some() {
               let name = format!("{}.{CHECKED_ACTION}{}", self.group, self.checked.len());
               entry.set_action_and_target_value(Some(&name), None);
               self.checked.push(item.clone());
            } else {
               // An entry without an action is shown but cannot be chosen.
               let name = format!("{}.{}", self.group, self.action);
               let name = if item.enabled { name.as_str() } else { "none.none" };
               entry.set_action_and_target_value(Some(name), Some(&item.id.to_variant()));
            }

            section.append_item(&entry);
         }

         menu.append_section(None, &section);
      }

      menu
   }

   /// Puts the actions of the entries with a check mark into the group; `run` takes an entry's id. Actions of a menu
   /// shown before go away.
   pub fn add_actions(&self, group: &impl IsA<gio::ActionMap>, run: impl Fn(&str) + Clone + 'static) {
      for (at, item) in self.checked.iter().enumerate() {
         let name = format!("{CHECKED_ACTION}{at}");
         let action =
            gio::SimpleAction::new_stateful(&name, None, &(item.checked == Some(true)).to_variant());
         action.set_enabled(item.enabled);
         let (run, id) = (run.clone(), item.id.clone());

         // The mark follows what the page says, not the click.
         action.connect_activate(move |_, _| run(&id));
         group.add_action(&action);
      }

      let mut at = self.checked.len();

      while group.lookup_action(&format!("{CHECKED_ACTION}{at}")).is_some() {
         group.remove_action(&format!("{CHECKED_ACTION}{at}"));
         at += 1;
      }
   }
}

/// How rows are chosen: one, or several together.
enum Selection {
   One(gtk::SingleSelection),
   Many(gtk::MultiSelection),
}

/// The view of the rows.
enum View {
   List(gtk::ListView),
   Table(gtk::ColumnView),
}

impl View {
   fn focus(&self, at: u32) {
      match self {
         Self::List(view) => view.scroll_to(at, gtk::ListScrollFlags::FOCUS, None),
         Self::Table(view) => view.scroll_to(at, None, gtk::ListScrollFlags::FOCUS, None),
      }
   }

   fn scroll_to(&self, at: u32) {
      match self {
         Self::List(view) => view.scroll_to(at, gtk::ListScrollFlags::NONE, None),
         Self::Table(view) => view.scroll_to(at, None, gtk::ListScrollFlags::NONE, None),
      }
   }
}

/// What a view was made for: the columns and how their cells are changed.
type Columns = (Vec<String>, Vec<CellForm>, Vec<String>);

/// Shows an element's rows and passes on what the user does with them.
pub struct RowList {
   /// What goes into the window.
   pub widget: gtk::ScrolledWindow,
   studio: StudioRef,
   id: String,
   model: gio::ListStore,
   selection: Selection,
   view: RefCell<Option<View>>,
   shown: RefCell<Vec<Row>>,
   columns: RefCell<Option<Columns>>,
   /// The chosen keys as the user left them.
   chosen: RefCell<String>,
   /// The chosen keys as the page gave them last.
   given: RefCell<String>,
   revealed: Cell<u64>,
   /// Whether rows can be dropped between others.
   drops_between: Cell<bool>,
   /// True while the rows are being filled: the selection's signals are not the user's.
   is_filling: Cell<bool>,
   /// What the desktop's own view can do with the entries besides the page's own menu.
   actions: RefCell<Vec<MenuItem>>,
}

/// The row a list item holds.
fn row_of(item: Option<glib::Object>) -> Option<Row> {
   let boxed = item.and_downcast::<glib::BoxedAnyObject>()?;
   let row = boxed.borrow::<Row>().clone();
   Some(row)
}

impl RowList {
   /// A list for an element.
   pub fn new(studio: &StudioRef, element: &Element) -> Rc<Self> {
      let model = gio::ListStore::new::<glib::BoxedAnyObject>();
      let selection = if element.many {
         Selection::Many(gtk::MultiSelection::new(Some(model.clone())))
      } else {
         let one = gtk::SingleSelection::builder()
            .model(&model)
            .autoselect(false)
            .can_unselect(true)
            .build();
         Selection::One(one)
      };
      let widget = gtk::ScrolledWindow::builder()
         .hscrollbar_policy(gtk::PolicyType::Automatic)
         .has_frame(true)
         .hexpand(true)
         .vexpand(element.grows)
         .min_content_height(LIST_HEIGHTS.0)
         .build();

      if !element.grows {
         widget.set_max_content_height(LIST_HEIGHTS.1);
         widget.set_propagate_natural_height(true);
      }

      let list = Rc::new(Self {
         widget,
         studio: studio.clone(),
         id: element.id.clone(),
         model,
         selection,
         view: RefCell::default(),
         shown: RefCell::default(),
         columns: RefCell::default(),
         chosen: RefCell::default(),
         given: RefCell::default(),
         revealed: Cell::new(0),
         drops_between: Cell::new(element.drops_between),
         is_filling: Cell::new(false),
         actions: RefCell::default(),
      });
      let weak = Rc::downgrade(&list);
      let changed = move || {
         let Some(list) = weak.upgrade().filter(|list| !list.is_filling.get()) else {
            return;
         };
         let value = list.value();

         if !value.is_empty() || matches!(list.selection, Selection::Many(_)) {
            list.chosen.replace(value.clone());
            list.studio.input(&list.id, Input::Value(value));
         }
      };

      match &list.selection {
         Selection::One(one) => {
            one.connect_selected_notify(move |_| changed());
         }
         Selection::Many(many) => {
            many.connect_selection_changed(move |_, _, _| changed());
         }
      }

      list
   }

   fn selection_model(&self) -> gtk::SelectionModel {
      match &self.selection {
         Selection::One(one) => one.clone().upcast(),
         Selection::Many(many) => many.clone().upcast(),
      }
   }

   /// The chosen row's key, or the chosen rows'.
   pub fn value(&self) -> String {
      let chosen = self.selection_model().selection();
      let shown = self.shown.borrow();
      let keys = (0..chosen.size()).filter_map(|i| shown.get(chosen.nth(i as u32) as usize));
      keys
         .map(|row| row.key.as_str())
         .collect::<Vec<_>>()
         .join(&KEY_MARK.to_string())
   }

   /// The view for the element's columns.
   fn build_view(self: &Rc<Self>, (titles, forms, tips): &Columns) {
      let weak = Rc::downgrade(self);
      let activate = move |at: u32| weak.upgrade().into_iter().for_each(|list| list.activate(at));
      let form = |column: usize| forms.get(column).cloned().unwrap_or_default();
      let (widget, view): (gtk::Widget, View) = if titles.is_empty() {
         let view = gtk::ListView::new(Some(self.selection_model()), Some(self.factory(0, form(0))));
         view.set_css_classes(&["navigation-sidebar", "dense-list"]);
         view.connect_activate(move |_, at| activate(at));
         (view.clone().upcast(), View::List(view))
      } else {
         let view = gtk::ColumnView::new(Some(self.selection_model()));
         view.set_css_classes(&["data-table", "cell-table"]);

         for (i, title) in titles.iter().enumerate() {
            let column = gtk::ColumnViewColumn::new(Some(title), Some(self.factory(i, form(i))));
            column.set_resizable(true);
            column.set_expand(i + 1 == titles.len());
            view.append_column(&column);
         }

         view.connect_activate(move |_, at| activate(at));

         // The first part of a table is the row of its titles.
         let mut next = view.first_child().and_then(|header| header.first_child());

         for tip in tips {
            let Some(title) = next else {
               break;
            };
            title.set_tooltip_text(Some(tip).filter(|tip| !tip.is_empty()).map(String::as_str));
            next = title.next_sibling();
         }

         (view.clone().upcast(), View::Table(view))
      };

      // A right click beside the rows: the menu of the list itself. Rows take theirs first, and what is dropped.
      self.add_menu(&widget, |_| None);
      self.add_drop(&widget, || Some(String::new()), false);
      self.widget.set_child(Some(&widget));
      self.view.replace(Some(view));
   }

   fn activate(&self, at: u32) {
      if let Some(row) = row_of(self.model.item(at)) {
         self.studio.input(&self.id, Input::ActivateRow(row.key));
      }
   }

   /// Makes the cells of a column.
   fn factory(self: &Rc<Self>, column: usize, form: CellForm) -> gtk::SignalListItemFactory {
      let factory = gtk::SignalListItemFactory::new();
      let weak = Rc::downgrade(self);
      factory.connect_setup(move |_, item| {
         if let (Some(list), Some(item)) = (weak.upgrade(), item.downcast_ref::<gtk::ListItem>()) {
            list.set_up_cell(item, column, &form);
         }
      });
      factory.connect_bind(move |_, item| {
         let item = item.downcast_ref::<gtk::ListItem>();
         let cell = item.and_then(|item| item.child()).and_downcast::<CellBox>();

         if let (Some(cell), Some(row)) = (cell, item.and_then(|item| row_of(item.item()))) {
            cell.fill(&row);
         }
      });
      factory
   }

   fn set_up_cell(self: &Rc<Self>, item: &gtk::ListItem, column: usize, form: &CellForm) {
      let (weak, holder) = (Rc::downgrade(self), item.downgrade());
      let cell = CellBox::new(column, form, move |act| {
         let item = holder.upgrade();
         let row = item.as_ref().and_then(|item| row_of(item.item()));

         if let (Some(list), Some(item), Some(row)) = (weak.upgrade(), item, row) {
            list.act(&item, &row, column, act);
         }
      });
      let holder = item.downgrade();
      let key = move || {
         holder
            .upgrade()
            .and_then(|item| row_of(item.item()))
            .map(|row| row.key)
      };
      let key_of_menu = key.clone();
      self.add_menu(&cell, move |_| key_of_menu());
      self.add_drag(&cell, key.clone());
      self.add_drop(&cell, key, true);
      item.set_child(Some(&cell));
   }

   fn act(&self, item: &gtk::ListItem, row: &Row, column: usize, act: CellAct) {
      let key = row.key.clone();

      match act {
         CellAct::Open => self.studio.input(&self.id, Input::OpenRow(key, !row.open)),
         CellAct::Tick(is_on) => {
            if row.checked != Some(is_on) {
               self.studio.input(&self.id, Input::CheckRow(key, is_on));
            }
         }
         CellAct::Edit(text) => {
            if row.cells.get(column) != Some(&text) {
               self.studio.input(&self.id, Input::EditCell(key, column, text));
               let cell = item.child().and_downcast::<CellBox>();

               // After a refusal the row is as it was, and not shown anew by itself.
               if let Some((cell, row)) = cell.zip(row_of(item.item())) {
                  cell.fill(&row);
               }
            }
         }
         // The cell takes the click: its row is chosen as with a click beside it.
         CellAct::Begin => {
            let selection = self.selection_model();

            if !selection.is_selected(item.position()) {
               selection.select_item(item.position(), true);
            }
         }
      }
   }

   /// Moves rows by dragging, where the element is a tree.
   fn add_drag(self: &Rc<Self>, cell: &CellBox, key: impl Fn() -> Option<String> + 'static) {
      let source = gtk::DragSource::new();
      source.set_actions(gdk::DragAction::MOVE);
      let weak = Rc::downgrade(self);
      source.connect_prepare(move |_, _, _| {
         let list = weak.upgrade()?;
         let can_move = list.is_tree() || list.drops_between.get();
         let key = key().filter(|_| can_move)?;
         Some(gdk::ContentProvider::for_value(&key.to_value()))
      });
      cell.add_controller(source);
   }

   fn is_tree(&self) -> bool {
      self.shown.borrow().iter().any(|row| row.is_group)
   }

   /// Where a row dropped at a height of another one goes: beside it, or onto it (nothing).
   fn side_at(&self, widget: &gtk::Widget, y: f64) -> Option<Side> {
      if !self.drops_between.get() {
         return None;
      }

      let share = y / f64::from(widget.height().max(1));

      // In a plain list nothing goes onto a row.
      let edge = if self.is_tree() { DROP_EDGE } else { 0.5 };

      if share < edge {
         Some(Side::Above)
      } else if share >= 1.0 - edge {
         Some(Side::Below)
      } else {
         None
      }
   }

   /// Takes a dragged row; `key` names the row it is dropped on (empty: beside the rows). `is_row`: it is a row's
   /// cell, and a row can be dropped above or below it.
   fn add_drop(
      self: &Rc<Self>,
      widget: &impl IsA<gtk::Widget>,
      key: impl Fn() -> Option<String> + 'static,
      is_row: bool,
   ) {
      let target = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);

      if is_row {
         let weak = Rc::downgrade(self);
         target.connect_motion(move |target, _, y| {
            if let (Some(list), Some(widget)) = (weak.upgrade(), target.widget()) {
               show_drop(&widget, list.side_at(&widget, y));
            }

            gdk::DragAction::MOVE
         });
         target.connect_leave(|target| target.widget().iter().for_each(|widget| show_drop(widget, None)));
      }

      let weak = Rc::downgrade(self);
      target.connect_drop(move |target, value, _, y| {
         let (Some(list), Ok(moved), Some(onto)) = (weak.upgrade(), value.get::<String>(), key()) else {
            return false;
         };

         // Text from elsewhere is not one of the rows.
         if !list.shown.borrow().iter().any(|row| row.key == moved) {
            return false;
         }

         let widget = target.widget().filter(|_| is_row);
         let side = widget.as_ref().and_then(|widget| list.side_at(widget, y));
         widget.iter().for_each(|widget| show_drop(widget, None));
         let input = match side {
            Some(side) => Input::DropBeside(moved, onto, side),
            None => Input::DropRow(moved, onto),
         };
         list.studio.input(&list.id, input);
         true
      });
      widget.add_controller(target);
   }

   /// Opens the core's menu on a right click.
   fn add_menu(
      self: &Rc<Self>,
      widget: &impl IsA<gtk::Widget>,
      key: impl Fn(&gtk::Widget) -> Option<String> + 'static,
   ) {
      let click = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY).build();
      let weak = Rc::downgrade(self);
      click.connect_pressed(move |gesture, _, x, y| {
         let (Some(list), Some(widget)) = (weak.upgrade(), gesture.widget()) else {
            return;
         };
         let row = key(&widget);
         list.choose_for_menu(row.as_deref());
         let entries = list.menu_of(row.as_deref());

         if !entries.is_empty() {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            list.open_menu(&widget, row, &entries, (x, y));
         }
      });
      widget.add_controller(click);
   }

   /// The entries of a row's menu: the page's own, then the list's actions that are not among them.
   fn menu_of(&self, row: Option<&str>) -> Vec<MenuItem> {
      let mut entries = self.studio.read(|window| {
         window
            .page()
            .map(|page| Page::row_menu(page, &self.id, row))
            .unwrap_or_default()
      });
      let plain = |label: &str| label.trim_end_matches("...").to_string();
      let known: Vec<String> = entries.iter().map(|entry| plain(&entry.label)).collect();
      let actions = self.actions.borrow();

      // Beside the rows nothing is chosen that could be changed.
      let mut own: Vec<MenuItem> = actions
         .iter()
         .filter(|action| !known.contains(&plain(&action.label)))
         .filter(|action| row.is_some() || action.role == Role::Add)
         .cloned()
         .collect();

      if !entries.is_empty() && !own.is_empty() {
         entries.push(MenuItem::line());
      }

      entries.append(&mut own);
      entries
   }

   /// The list's actions are for what is chosen: a click for the menu chooses its row first.
   fn choose_for_menu(&self, row: Option<&str>) {
      if self.actions.borrow().is_empty() {
         return;
      }

      let at = row.and_then(|row| self.shown.borrow().iter().position(|shown| shown.key == row));
      let selection = self.selection_model();

      let Some(at) = at.map(|at| at as u32) else {
         return;
      };

      if !selection.is_selected(at) {
         selection.select_item(at, true);
      }

      // The list's keys work once the menu is closed.
      if let Some(view) = self.view.borrow().as_ref() {
         view.focus(at);
      }
   }

   /// The keys go back to the chosen row after its menu, unless they are somewhere else already.
   fn regain_keys(self: &Rc<Self>) {
      let has_focus = self.widget.root().is_some_and(|root| root.focus().is_some());
      let chosen = self.value();
      let row = chosen.split(KEY_MARK).next().filter(|row| !row.is_empty());

      if let Some(row) = row.filter(|_| !has_focus && !self.actions.borrow().is_empty()) {
         self.focus_row(row);
      }
   }

   /// Opens the menu of the chosen row, for the keys.
   pub fn open_menu_of_chosen(self: &Rc<Self>) -> glib::Propagation {
      let focus = self.widget.root().and_then(|root| root.focus());
      let chosen = self.value();
      let row = chosen.split(KEY_MARK).next().filter(|row| !row.is_empty());
      let entries = self.menu_of(row);

      let Some(focus) = focus.filter(|_| !entries.is_empty()) else {
         return glib::Propagation::Proceed;
      };
      let at = (f64::from(MENU_OFFSET), f64::from(focus.height()));
      self.open_menu(&focus, row.map(str::to_string), &entries, at);
      glib::Propagation::Stop
   }

   /// Takes what can be done with the entries.
   pub fn set_actions(&self, actions: &[MenuItem]) {
      if *self.actions.borrow() != actions {
         self.actions.replace(actions.to_vec());
      }
   }

   /// Does something with the chosen entries.
   pub fn press(self: &Rc<Self>, action: &MenuItem) {
      if action.role == Role::Remove {
         self.expect_removal();
      }

      self.studio.input(&action.id, Input::Press);
   }

   /// A row will be gone if the user's wish comes true: then the window offers to undo it.
   fn expect_removal(self: &Rc<Self>) {
      let (list, before) = (Rc::downgrade(self), self.shown.borrow().len());
      self.studio.expect_removal(move || {
         list
            .upgrade()
            .is_some_and(|list| list.shown.borrow().len() < before)
      });
   }

   fn open_menu(
      self: &Rc<Self>,
      widget: &gtk::Widget,
      row: Option<String>,
      entries: &[MenuItem],
      at: (f64, f64),
   ) {
      let action = gio::SimpleAction::new(MENU_ACTION, Some(glib::VariantTy::STRING));
      let list = self.clone();
      let run = move |chosen: &str| {
         let own = list.actions.borrow().iter().find(|own| own.id == chosen).cloned();

         if let Some(action) = own {
            list.press(&action);
            return;
         }

         if REMOVALS.contains(&chosen) {
            list.expect_removal();
         }

         list.studio.change(|window| {
            if let Some(page) = window.page_mut() {
               page.menu_chosen(&list.id, row.as_deref(), chosen);
            }
         });
      };
      let runner = run.clone();
      action.connect_activate(move |_, chosen| {
         if let Some(chosen) = chosen.and_then(glib::Variant::get::<String>) {
            runner(&chosen);
         }
      });
      let group = gio::SimpleActionGroup::new();
      group.add_action(&action);
      let mut maker = MenuMaker::new(MENU_GROUP, MENU_ACTION);
      let popover = gtk::PopoverMenu::from_model(Some(&maker.menu(entries)));
      maker.add_actions(&group, run);
      popover.insert_action_group(MENU_GROUP, Some(&group));

      // The popover belongs to the list, which outlives the row under the pointer.
      let place = widget.compute_point(&self.widget, &gtk::graphene::Point::new(at.0 as f32, at.1 as f32));
      popover.set_parent(&self.widget);
      popover.set_has_arrow(false);
      popover.set_halign(gtk::Align::Start);
      let (x, y) = place.map_or(at, |point| (f64::from(point.x()), f64::from(point.y())));
      popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
      let list = Rc::downgrade(self);
      popover.connect_closed(move |popover| {
         // The chosen action runs after the popover closed.
         let (popover, list) = (popover.clone(), list.clone());
         glib::idle_add_local_once(move || {
            popover.unparent();
            list.upgrade().into_iter().for_each(|list| list.regain_keys());
         });
      });
      popover.popup();
   }

   /// Shows an element's rows. Rows stay as they are where nothing about them changed, and the view stays where it is.
   pub fn show(self: &Rc<Self>, element: &Element) {
      self.is_filling.set(true);
      self.drops_between.set(element.drops_between);
      let columns = (
         element.columns.clone(),
         element.cells.clone(),
         element.column_tips.clone(),
      );

      if self.columns.borrow().as_ref() != Some(&columns) {
         let (across, down) = (
            self.widget.hadjustment().value(),
            self.widget.vadjustment().value(),
         );
         self.build_view(&columns);
         self.columns.replace(Some(columns));
         let scroller = self.widget.clone();

         // The new view has its size after the next frame.
         glib::idle_add_local_once(move || {
            scroller.hadjustment().set_value(across);
            scroller.vadjustment().set_value(down);
         });
      }

      let wanted = visible(&element.rows);
      let mut shown = self.shown.borrow_mut();

      // Only the rows between the first and the last difference are replaced.
      let same_start = shown.iter().zip(&wanted).take_while(|(a, b)| a == b).count();
      let left = shown.len().min(wanted.len()) - same_start;
      let same_end = shown
         .iter()
         .rev()
         .zip(wanted.iter().rev())
         .take(left)
         .take_while(|(a, b)| a == b)
         .count();
      let removed = shown.len() - same_end - same_start;
      let added: Vec<glib::Object> = wanted[same_start..wanted.len() - same_end]
         .iter()
         .map(|row| glib::BoxedAnyObject::new(row.clone()).upcast())
         .collect();

      // A replaced row takes the focus with it.
      let replaced = same_start..same_start + removed;
      let focus = self.widget.root().and_then(|root| root.focus());
      let focused = focus
         .filter(|focus| focus.is_ancestor(&self.widget))
         .and_then(|_| {
            replaced
               .clone()
               .find(|at| self.selection_model().is_selected(*at as u32))
         })
         .map(|at| shown[at].key.clone());

      if removed > 0 || !added.is_empty() {
         self.model.splice(same_start as u32, removed as u32, &added);

         // The view keeps to a row it showed. If that one is gone, rows at the top may stay empty until it is moved.
         if self.widget.vadjustment().value() <= 0.0
            && !wanted.is_empty()
            && let Some(view) = self.view.borrow().as_ref()
         {
            view.scroll_to(0);
         }
      }

      *shown = wanted;
      drop(shown);
      self.choose(element);

      if let Some(key) = focused {
         self.focus_row(&key);
      }

      self.is_filling.set(false);
   }

   /// Puts the focus on a row, if it is there.
   fn focus_row(self: &Rc<Self>, key: &str) {
      let at = self.shown.borrow().iter().position(|row| row.key == key);

      if let (Some(at), Some(view)) = (at, self.view.borrow().as_ref()) {
         view.focus(at as u32);

         // The list may have another height after the page changed.
         let list = Rc::downgrade(self);
         glib::idle_add_local_once(move || {
            if let Some(list) = list.upgrade()
               && let Some(view) = list.view.borrow().as_ref()
            {
               view.scroll_to(at as u32);
            }
         });
      }
   }

   /// Chooses the element's rows. A row the page chose is brought into view, one the user chose already is.
   fn choose(&self, element: &Element) {
      let shown = self.shown.borrow();
      let place = |key: &str| shown.iter().position(|row| row.key == key).map(|at| at as u32);
      let first = match &self.selection {
         Selection::One(one) => {
            let at = place(&element.value);
            // The keys go on from a heading that the page does not take for an answer.
            let is_passing = *self.given.borrow() == element.value
               && self.widget.focus_child().is_some()
               && shown.get(one.selected() as usize).is_some_and(|row| row.is_group);

            if !is_passing {
               one.set_selected(at.unwrap_or(gtk::INVALID_LIST_POSITION));
            }

            at
         }
         Selection::Many(many) => {
            let wanted = gtk::Bitset::new_empty();
            element.value.split(KEY_MARK).filter_map(place).for_each(|at| {
               wanted.add(at);
            });

            if !wanted.equals(&many.selection()) {
               many.set_selection(&wanted, &gtk::Bitset::new_range(0, shown.len() as u32));
            }

            (!wanted.is_empty()).then(|| wanted.minimum())
         }
      };
      let is_new = *self.chosen.borrow() != element.value;
      let is_asked = self.revealed.replace(element.reveal.request) != element.reveal.request;

      // A line of a log, or what is chosen.
      let line = u32::try_from(element.reveal.line).unwrap_or_default();
      let line = (is_asked && line > 0 && line as usize <= shown.len()).then(|| line - 1);
      let wanted = line.or(first.filter(|_| is_new || is_asked));

      if let (Some(at), Some(view)) = (wanted, self.view.borrow().as_ref()) {
         // The keys go on from an entry that was just added.
         let has_keys = !self.actions.borrow().is_empty() && self.widget.focus_child().is_some();

         if has_keys && is_new && line.is_none() {
            view.focus(at);
         } else {
            view.scroll_to(at);
         }
      }

      self.chosen.replace(element.value.clone());
      self.given.replace(element.value.clone());
   }
}

/// Draws a line where a row would go, above or below another one.
fn show_drop(widget: &gtk::Widget, side: Option<Side>) {
   for (class, own) in [("drop-above", Side::Above), ("drop-below", Side::Below)] {
      if side == Some(own) {
         widget.add_css_class(class);
      } else {
         widget.remove_css_class(class);
      }
   }
}

/// The rows that no closed group hides.
fn visible(rows: &[Row]) -> Vec<Row> {
   let mut closed_at = None;
   let mut out = Vec::new();

   for row in rows {
      if closed_at.is_some_and(|depth| row.depth > depth) {
         continue;
      }

      closed_at = (row.is_group && !row.open).then_some(row.depth);
      out.push(row.clone());
   }

   out
}
