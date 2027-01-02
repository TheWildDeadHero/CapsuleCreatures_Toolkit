//! Shows the core's elements with GNOME's controls.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use studio_core::studio::{Element, Input, Kind};

use crate::canvas::CanvasView;
use crate::fields::{
   CHOICE_LETTERS, Control, Read, Update, make_problem, make_progress, make_text, suggests,
};
use crate::narrow::narrow;
use crate::native::arrange::{FORM_WIDTH, arrange_form, arrange_line, is_wide, make_line};
use crate::native::list_actions::ActionStrip;
use crate::row_list::RowList;
use crate::studio::StudioRef;
use crate::styles::BY_DEFAULT;
use crate::tab_list::tab_list;

/// Pixels between controls.
const SPACING: i32 = 6;

/// Pixels around a pane.
const MARGIN: i32 = 12;

/// Most tabs beside each other; more stand below each other at the side.
const MOST_TABS_ABOVE: usize = 6;

/// The value of what is on.
const TRUE: &str = "true";

/// A control as the form keeps it.
pub type NodeRef = Rc<Node>;

/// What a control was made for: while it is the same, the control is used again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
   id: String,
   kind: Kind,
   has_label: bool,
   suggests: bool,
   takes_enter: bool,
}

impl Signature {
   fn of(element: &Element) -> Self {
      Self {
         id: element.id.clone(),
         kind: element.kind,
         has_label: !element.label.is_empty(),
         suggests: suggests(element),
         takes_enter: element.takes_enter,
      }
   }
}

/// An element's control.
pub struct Node {
   id: String,
   /// The element's kind.
   pub kind: Kind,
   /// What the control was made for.
   pub signature: Signature,
   /// What is in the form.
   pub widget: gtk::Widget,
   /// The box that holds the elements inside.
   body: Option<gtk::Box>,
   update: Update,
   read: Option<Read>,
   /// The value shown last.
   value: RefCell<String>,
   children: RefCell<Vec<NodeRef>>,
   /// The elements inside it was arranged for.
   structure: RefCell<Vec<Signature>>,
}

/// What the controls of a form share.
pub struct Shared {
   /// The window's state.
   pub studio: StudioRef,
   /// True: every change goes to the page at once; false: the values are asked for (a dialog).
   pub is_live: bool,
   /// True: the form stands in the desktop's own view; false: it is laid out as in the Python editor.
   pub is_native: bool,
   nodes: RefCell<HashMap<String, NodeRef>>,
   canvases: RefCell<HashMap<String, Rc<CanvasView>>>,
   /// True while controls are being filled: their signals are not the user's.
   pub is_filling: Cell<bool>,
   /// What happens when the user changed a value of a dialog's form.
   on_change: RefCell<Option<Rc<dyn Fn()>>>,
}

impl Shared {
   /// Passes a new value on, unless it is the one shown.
   pub fn send(&self, id: &str, value: String) {
      if self.is_filling.get() {
         return;
      }

      let is_new = self
         .nodes
         .borrow()
         .get(id)
         .is_some_and(|node| node.value.replace(value.clone()) != value);

      if is_new && self.is_live {
         self.studio.input(id, Input::Value(value));
      } else if is_new && let Some(listener) = self.on_change.borrow().clone() {
         // The control that changed is not done yet.
         glib::idle_add_local_once(move || listener());
      }
   }
}

impl Shared {
   /// Tells the page about Enter in a control, after what was typed in it.
   pub fn enter(&self, id: &str, value: String) {
      self.send(id, value);

      if self.is_live {
         self.studio.input(id, Input::Enter);
      }
   }
}

/// Shows a form of the core and passes on what the user does with it. Controls stay as they are while the form still
/// holds them, so a change never takes the focus, a selection or a scroll position away.
pub struct FormView {
   /// What goes into the window.
   pub widget: gtk::Box,
   shared: Rc<Shared>,
   root: RefCell<Option<NodeRef>>,
}

impl FormView {
   /// An empty form.
   pub fn new(studio: &StudioRef, is_live: bool) -> Self {
      Self::made(studio, is_live, false)
   }

   /// An empty form for the desktop's own view.
   pub fn native(studio: &StudioRef) -> Self {
      Self::made(studio, true, true)
   }

   fn made(studio: &StudioRef, is_live: bool, is_native: bool) -> Self {
      let shared = Shared {
         studio: studio.clone(),
         is_live,
         is_native,
         nodes: RefCell::default(),
         canvases: RefCell::default(),
         is_filling: Cell::new(false),
         on_change: RefCell::default(),
      };
      let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
      Self {
         widget,
         shared: Rc::new(shared),
         root: RefCell::default(),
      }
   }

   /// Shows an element and everything inside it.
   pub fn show(&self, form: &Element) {
      let known = self.root.borrow().clone();
      let known = known.filter(|root| root.id == form.id && root.kind == form.kind);
      let root = known.unwrap_or_else(|| {
         // Another form than before: nothing of the old one stays.
         if let Some(old) = self.root.take() {
            self.widget.remove(&old.widget);
            self.shared.nodes.borrow_mut().clear();
            self.shared.canvases.borrow_mut().clear();
         }

         let root = self.shared.make(form, false);

         // A bar of tools has its room around it from the bar.
         let root = if form.kind == Kind::Row {
            root
         } else {
            with_margins(root)
         };
         self.widget.append(&root.widget);
         self.root.replace(Some(root.clone()));
         root
      });
      self.shared.is_filling.set(true);
      self.shared.show(&root, form);
      self.shared.is_filling.set(false);
   }

   /// Shows new values of some elements that are already there.
   pub fn update(&self, elements: &[Element]) {
      self.shared.is_filling.set(true);

      for element in elements {
         let known = self.shared.nodes.borrow().get(&element.id).cloned();

         if let Some(node) = known {
            self.shared.fill(&node, element);
         }
      }

      self.shared.is_filling.set(false);

      // What the mouse is over shows on the canvases too.
      let canvases: Vec<_> = self.shared.canvases.borrow().values().cloned().collect();
      canvases
         .iter()
         .filter(|canvas| canvas.widget.is_mapped())
         .for_each(|canvas| canvas.refresh());
   }

   /// Calls something after the user changed a value of a dialog's form.
   pub fn listen(&self, listener: impl Fn() + 'static) {
      self.shared.on_change.replace(Some(Rc::new(listener)));
   }

   /// Gives the page what the user typed into a field and did not leave yet.
   pub fn commit(&self) {
      let nodes: Vec<NodeRef> = self.shared.nodes.borrow().values().cloned().collect();
      let edited = nodes
         .iter()
         .find(|node| node.kind != Kind::Rows && node.read.is_some() && has_focus(&node.widget));

      if let Some((node, read)) = edited.and_then(|node| Some((node, node.read.as_ref()?))) {
         self.shared.send(&node.id, read());
      }
   }

   /// The values of every control, by the elements' names.
   pub fn values(&self) -> BTreeMap<String, String> {
      let nodes = self.shared.nodes.borrow();
      nodes
         .values()
         .filter_map(|node| Some((node.id.clone(), node.read.as_ref()?())))
         .collect()
   }

   /// Puts the cursor into the first line of text.
   pub fn focus_line(&self) {
      let nodes = self.shared.nodes.borrow();

      if let Some(node) = nodes.values().find(|node| node.kind == Kind::Line) {
         node.widget.grab_focus();
      }
   }
}

/// Whether the user is in a control.
fn has_focus(widget: &gtk::Widget) -> bool {
   let focus = widget.root().and_then(|root| root.focus());
   focus.is_some_and(|focus| focus == *widget || focus.is_ancestor(widget))
}

/// Gives a control the focus back; what is marked in a line of text stays as it is.
fn regain_focus(widget: &gtk::Widget) {
   match widget.downcast_ref::<gtk::Text>() {
      Some(line) => {
         line.grab_focus_without_selecting();
      }
      None => {
         widget.grab_focus();
      }
   }
}

/// Whether an element stands as a row of a boxed list where elements are below each other.
pub fn is_list_row(signature: &Signature) -> bool {
   let is_named_field = signature.has_label
      && matches!(
         signature.kind,
         Kind::Choice | Kind::Number | Kind::Decimal | Kind::Line | Kind::Color | Kind::Check
      );
   is_named_field || signature.kind == Kind::Field
}

impl Shared {
   // -- making controls ----------------------------------------------------------------------------------------------

   /// Makes an element's control, without the elements inside it. `is_row`: it goes into a boxed list.
   fn make_control(self: &Rc<Self>, element: &Element, is_row: bool) -> Control {
      match element.kind {
         Kind::Split | Kind::Column | Kind::Row | Kind::Scroll | Kind::Section | Kind::Tabs => {
            self.make_container(element)
         }
         Kind::Field => {
            let (row, body, title) = make_line();
            let update = move |shown: &Element| {
               title.set_label(&shown.label);
               title.set_visible(!shown.label.is_empty());
            };
            Control::new(&row, update).holding(&body)
         }
         Kind::Group => {
            let body = gtk::Box::new(gtk::Orientation::Vertical, SPACING);
            let title = gtk::Label::builder()
               .xalign(0.0)
               .wrap(true)
               .css_classes(["heading"])
               .build();
            let group = gtk::Box::new(gtk::Orientation::Vertical, SPACING);
            group.append(&title);
            group.append(&body);
            Control::new(&group, move |shown| title.set_label(&shown.label)).holding(&body)
         }
         Kind::Problem if self.is_native => make_problem(),
         Kind::Heading | Kind::Text | Kind::Note | Kind::Problem => make_text(element),
         Kind::Progress => make_progress(),
         Kind::Button | Kind::Toggle => self.make_button(element),
         Kind::Check => self.make_check(element, is_row),
         Kind::Choice => self.make_choice(element, is_row),
         Kind::Menu => self.make_menu(element),
         Kind::Number | Kind::Decimal => self.make_number(element, is_row),
         Kind::Color => self.make_color(element, is_row),
         Kind::Line => self.make_line(element, is_row),
         Kind::Search => self.make_search(element),
         Kind::Slider => self.make_slider(element),
         Kind::Code => self.make_code(element),
         Kind::Lines => self.make_lines(element),
         Kind::Rows => {
            let rows = RowList::new(&self.studio, element);
            let read = rows.clone();

            if self.is_native {
               let strip = ActionStrip::new(&rows);
               let widget = strip.widget.clone();
               let update = move |shown: &Element, _: bool| {
                  rows.show(shown);
                  strip.show(&shown.items);
               };
               return self
                  .under_label(element, &widget, update)
                  .reading(move || read.value());
            }

            let update = move |shown: &Element, _: bool| rows.show(shown);
            self
               .under_label(element, &read.widget, update)
               .reading(move || read.value())
         }
         Kind::Canvas => {
            let canvas = CanvasView::new(&self.studio, &element.id, element.grows);
            self
               .canvases
               .borrow_mut()
               .insert(element.id.clone(), canvas.clone());
            Control::new(&canvas.widget.clone(), move |_| canvas.refresh())
         }
      }
   }

   fn make(self: &Rc<Self>, element: &Element, is_row: bool) -> NodeRef {
      let control = self.make_control(element, is_row);
      let node = Rc::new(Node {
         id: element.id.clone(),
         kind: element.kind,
         signature: Signature::of(element),
         widget: control.widget,
         body: control.body,
         update: control.update,
         read: control.read,
         value: RefCell::default(),
         children: RefCell::default(),
         structure: RefCell::default(),
      });
      node.widget.set_widget_name(&element.id);
      self.nodes.borrow_mut().insert(element.id.clone(), node.clone());
      node
   }

   fn make_container(self: &Rc<Self>, element: &Element) -> Control {
      let body = gtk::Box::new(gtk::Orientation::Vertical, SPACING);
      body.set_hexpand(true);

      if element.width > 0 {
         body.set_hexpand(false);
      }

      match element.kind {
         Kind::Scroll => {
            let scroller = gtk::ScrolledWindow::builder()
               .hscrollbar_policy(gtk::PolicyType::Never)
               .propagate_natural_height(true)
               .vexpand(true)
               .build();

            // A form of fields is no wider than it is easy to read.
            if self.is_native {
               let clamp = adw::Clamp::builder().child(&body).build();
               scroller.set_child(Some(&clamp));
               let update = move |shown: &Element| {
                  let widest = if is_wide(shown) { i32::MAX } else { FORM_WIDTH };
                  clamp.set_maximum_size(widest);
                  clamp.set_tightening_threshold(widest);
               };
               return Control::new(&scroller, update).holding(&body);
            }

            scroller.set_child(Some(&body));
            Control::new(&scroller, |_| {}).holding(&body)
         }
         Kind::Section => {
            // A long title wraps: it would make its column as wide as itself.
            let title = gtk::Label::builder()
               .xalign(0.0)
               .wrap(true)
               .width_chars(CHOICE_LETTERS)
               .build();
            let expander = gtk::Expander::builder().child(&body).label_widget(&title).build();
            body.set_margin_top(SPACING);

            if self.is_native {
               title.add_css_class("heading");
            }

            let (shared, id) = (Rc::downgrade(self), element.id.clone());
            expander.connect_expanded_notify(move |expander| {
               if let Some(shared) = shared.upgrade() {
                  shared.send(&id, expander.is_expanded().to_string());
               }
            });
            let shown = expander.clone();
            let update = move |element: &Element| {
               title.set_label(&element.label);
               shown.set_expanded(element.value == TRUE);
            };
            Control::new(&expander, update).holding(&body)
         }
         Kind::Split => {
            body.set_vexpand(true);
            body.set_orientation(gtk::Orientation::Horizontal);
            Control::new(&body, |_| {}).holding(&body)
         }
         Kind::Tabs => self.make_tabs(element, &body),
         _ => Control::new(&body, |_| {}).holding(&body),
      }
   }

   /// Tabs: beside each other above their pages, or in a list at the side where there are many.
   fn make_tabs(self: &Rc<Self>, element: &Element, body: &gtk::Box) -> Control {
      let stack = adw::ViewStack::builder().vexpand(true).hexpand(true).build();
      // A page is as large as it needs to be itself, not as the largest one.
      stack.set_vhomogeneous(false);
      stack.set_hhomogeneous(false);

      if element.children.len() > MOST_TABS_ABOVE {
         let list = tab_list(&stack);
         body.set_orientation(gtk::Orientation::Horizontal);
         body.append(&list);
         body.append(&gtk::Separator::new(gtk::Orientation::Vertical));
      } else {
         let switcher = adw::InlineViewSwitcher::builder()
            .stack(&stack)
            .display_mode(adw::InlineViewSwitcherDisplayMode::Labels)
            .halign(gtk::Align::Center)
            .margin_top(SPACING)
            .build();
         body.append(&switcher);
      }

      body.append(&stack);
      body.set_vexpand(true);
      let (shared, id) = (Rc::downgrade(self), element.id.clone());
      stack.connect_visible_child_name_notify(move |stack| {
         if let (Some(shared), Some(name)) = (shared.upgrade(), stack.visible_child_name()) {
            shared.send(&id, name.to_string());
         }
      });
      let update = move |element: &Element| {
         for child in &element.children {
            if let Some(page) = stack.child_by_name(&child.id).map(|widget| stack.page(&widget)) {
               page.set_title(Some(&child.label));
            }
         }

         if stack.child_by_name(&element.value).is_some() {
            stack.set_visible_child_name(&element.value);
         }
      };
      Control::new(body, update).holding(body)
   }

   // -- showing ------------------------------------------------------------------------------------------------------

   /// Shows an element's value, help and state.
   fn fill(&self, node: &Node, element: &Element) {
      let is_known = node.value.replace(element.value.clone()) == element.value;
      let is_typing = is_known && has_focus(&node.widget);
      node.widget.set_sensitive(element.enabled);
      node.widget.set_tooltip_text(
         Some(&element.tip)
            .filter(|tip| !tip.is_empty())
            .map(String::as_str),
      );
      (node.update)(element, is_typing);

      // What the user is typing is no default, whatever the page still knows.
      if !element.is_default {
         node.widget.remove_css_class(BY_DEFAULT);
      } else if !is_typing {
         node.widget.add_css_class(BY_DEFAULT);
      }
   }

   /// Shows an element and those inside it.
   fn show(self: &Rc<Self>, node: &NodeRef, element: &Element) {
      let structure: Vec<Signature> = element.children.iter().map(Signature::of).collect();

      if node.body.is_some() && *node.structure.borrow() != structure {
         let focus = node.widget.root().and_then(|root| root.focus());
         self.arrange(node, element);
         node.structure.replace(structure);

         // Moving the controls takes the focus away from the one the user is in.
         if let Some(focus) = focus.filter(|focus| focus.is_ancestor(&node.widget) && !focus.has_focus()) {
            regain_focus(&focus);
         }
      }

      let children = node.children.borrow().clone();

      for (child, shown) in children.iter().zip(&element.children) {
         // Only the tab in front comes with what is inside; the others keep their controls for when they come back.
         if element.kind != Kind::Tabs || shown.id == element.value || !shown.children.is_empty() {
            self.show(child, shown);
         }
      }

      if node.body.is_some() {
         node.widget.set_vexpand(element.fills_height());
      }

      self.fill(node, element);
   }

   /// Takes a control and those inside it out of the form.
   fn forget(&self, node: &NodeRef) {
      if self
         .nodes
         .borrow()
         .get(&node.id)
         .is_some_and(|known| Rc::ptr_eq(known, node))
      {
         self.nodes.borrow_mut().remove(&node.id);
         self.canvases.borrow_mut().remove(&node.id);
      }

      node.children.borrow().iter().for_each(|child| self.forget(child));
   }

   /// Puts the controls of a container into their places. Controls the form still holds are used again.
   fn arrange(self: &Rc<Self>, node: &NodeRef, element: &Element) {
      let Some(body) = &node.body else {
         return;
      };
      let mut old = node.children.take();
      let before: Vec<gtk::Widget> = old.iter().map(|node| node.widget.clone()).collect();
      let is_column = matches!(
         element.kind,
         Kind::Column | Kind::Scroll | Kind::Section | Kind::Group
      );
      let mut children = Vec::new();

      for child in &element.children {
         let wanted = Signature::of(child);
         let known = old.iter().position(|node| node.signature == wanted);
         let made = known.map(|at| old.remove(at));
         children.push(made.unwrap_or_else(|| match element.kind {
            Kind::Split => with_margins(self.make(child, false)),
            Kind::Tabs => {
               // The tab shows its page's label itself.
               let unnamed = Element {
                  label: String::new(),
                  ..child.clone()
               };
               with_margins(self.make(&unnamed, false))
            }
            _ => self.make(child, is_column && is_list_row(&Signature::of(child))),
         }));
      }

      old.iter().for_each(|gone| self.forget(gone));

      match element.kind {
         Kind::Split if swap_panes(&before, &children, element) => {}
         Kind::Split => arrange_split(body, &children, element),
         Kind::Tabs => arrange_tabs(body, &children, element),
         Kind::Row => {
            clear(body, &children);

            // What takes the room that is left does so on its own line of the row.
            let wrap = adw::WrapBox::builder()
               .child_spacing(SPACING)
               .line_spacing(SPACING)
               .build();
            children.iter().for_each(|child| wrap.append(&child.widget));
            body.append(&wrap);
         }
         Kind::Field => arrange_line(body, &children, element),
         _ if self.is_native => arrange_form(body, &children),
         _ => arrange_column(body, &children),
      }

      node.children.replace(children);
   }
}

/// A pane or a tab's page with room around what is in it. What is divided again leaves that to its parts.
fn with_margins(node: NodeRef) -> NodeRef {
   if let Some(body) = node
      .body
      .as_ref()
      .filter(|_| !matches!(node.kind, Kind::Split | Kind::Tabs))
   {
      body.set_margin_top(MARGIN);
      body.set_margin_bottom(MARGIN);
      body.set_margin_start(MARGIN);
      body.set_margin_end(MARGIN);
   }

   node
}

/// Empties a box. Controls that are used again leave the lists they are in.
fn clear(body: &gtk::Box, kept: &[NodeRef]) {
   for child in kept {
      detach(&child.widget);
   }

   while let Some(child) = body.first_child() {
      body.remove(&child);
   }
}

/// Takes a control out of the container it is in.
pub fn detach(widget: &gtk::Widget) {
   let Some(parent) = widget.parent() else {
      return;
   };

   if let Some(list) = parent.downcast_ref::<gtk::ListBox>() {
      list.remove(widget);
   } else if let Some(holder) = parent.downcast_ref::<gtk::Box>() {
      holder.remove(widget);
   } else if let Some(wrap) = parent.downcast_ref::<adw::WrapBox>() {
      wrap.remove(widget);
   } else if let Some(paned) = parent.downcast_ref::<gtk::Paned>() {
      if paned.start_child().as_ref() == Some(widget) {
         paned.set_start_child(gtk::Widget::NONE);
      } else {
         paned.set_end_child(gtk::Widget::NONE);
      }
   }
}

/// Controls below each other. Those that stay are not taken out: a list would lose the row that the keys are on.
fn arrange_column(body: &gtk::Box, children: &[NodeRef]) {
   let stays = |widget: &gtk::Widget| {
      children
         .iter()
         .any(|child| child.widget == *widget && !is_list_row(&child.signature))
   };
   let mut next = body.first_child();

   while let Some(widget) = next {
      next = widget.next_sibling();

      if !stays(&widget) {
         body.remove(&widget);
      }
   }

   let mut list: Option<gtk::ListBox> = None;
   let mut last: Option<gtk::Widget> = None;

   for child in children {
      if is_list_row(&child.signature) {
         detach(&child.widget);

         // Fields that follow each other make one boxed list.
         let boxed = list.get_or_insert_with(|| {
            let made = gtk::ListBox::builder()
               .selection_mode(gtk::SelectionMode::None)
               .css_classes(["boxed-list"])
               .build();
            let holder = narrow(&made);
            body.insert_child_after(&holder, last.as_ref());
            last = Some(holder.upcast());
            made
         });
         boxed.append(&child.widget);
         continue;
      }

      list = None;

      // A button is as wide as its text.
      if matches!(child.kind, Kind::Button | Kind::Menu) {
         child.widget.set_halign(gtk::Align::Start);
      }

      if child.widget.parent().as_ref() == Some(body.upcast_ref()) {
         body.reorder_child_after(&child.widget, last.as_ref());
      } else {
         detach(&child.widget);
         body.insert_child_after(&child.widget, last.as_ref());
      }

      last = Some(child.widget.clone());
   }
}

/// Panes beside each other: each but the last is the start of a pair with everything after it.
fn arrange_split(body: &gtk::Box, children: &[NodeRef], element: &Element) {
   clear(body, children);
   let Some((last, first)) = children.split_last() else {
      return;
   };
   let mut rest = last.widget.clone();

   for (i, child) in first.iter().enumerate().rev() {
      let paned = gtk::Paned::builder()
         .orientation(gtk::Orientation::Horizontal)
         .hexpand(true)
         .start_child(&child.widget)
         .end_child(&rest)
         .shrink_start_child(false)
         .shrink_end_child(false)
         .resize_start_child(element.children[i].width == 0)
         .resize_end_child(element.children[i + 1..].iter().any(|after| after.width == 0))
         .build();

      if element.children[i].width > 0 {
         paned.set_position(element.children[i].width + MARGIN + MARGIN);
      } else if element.children[i + 1..].iter().all(|after| after.width == 0) {
         share_evenly(&paned, children.len() - i);
      }

      rest = paned.upcast();
   }

   for (child, shown) in children.iter().zip(&element.children) {
      if shown.width > 0 {
         child.widget.set_size_request(shown.width, 1);
      }
   }

   body.append(&rest);
}

/// Gives the first of some panes without widths of their own its even share, once there is room: GTK would divide it by
/// what each asks for, and cut off a wide table beside an empty list.
fn share_evenly(paned: &gtk::Paned, panes: usize) {
   let has_share = Cell::new(false);
   paned.connect_max_position_notify(move |paned| {
      let share = paned.width() / i32::try_from(panes).unwrap_or(1);

      if share > 0 && !has_share.replace(true) {
         paned.set_position(share);
      }
   });
}

/// Puts new panes where others were, if nothing else changes: the other panes keep the focus, and the lines between
/// them stay where the user moved them. Tells whether that was all.
fn swap_panes(before: &[gtk::Widget], children: &[NodeRef], element: &Element) -> bool {
   let changes = || {
      let after = children.iter().zip(&element.children);
      before
         .iter()
         .zip(after)
         .filter(|(old, (child, _))| **old != child.widget)
   };
   let can_swap = before.len() == children.len()
      && before.len() > 1
      && changes().all(|(old, (child, shown))| {
         old.parent().is_some_and(|parent| parent.is::<gtk::Paned>())
            && child.widget.parent().is_none()
            && (old.width_request() > 0) == (shown.width > 0)
      });

   if can_swap {
      for (old, (child, shown)) in changes() {
         let Some(paned) = old.parent().and_downcast::<gtk::Paned>() else {
            continue;
         };

         if paned.start_child().as_ref() == Some(old) {
            paned.set_start_child(Some(&child.widget));
         } else {
            paned.set_end_child(Some(&child.widget));
         }

         if shown.width > 0 {
            child.widget.set_size_request(shown.width, 1);
         }
      }
   }

   can_swap
}

fn arrange_tabs(body: &gtk::Box, children: &[NodeRef], element: &Element) {
   let Some(stack) = body.last_child().and_downcast::<adw::ViewStack>() else {
      return;
   };

   while let Some(child) = stack.first_child() {
      stack.remove(&child);
   }

   for (child, shown) in children.iter().zip(&element.children) {
      stack.add_titled(&child.widget, Some(&shown.id), &shown.label);
   }
}
