//! A page taken apart: its tools above, what chooses what it shows at the start, what tells about it at the end, and
//! the page itself between them.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gdk, glib};
use studio_core::studio::{Dock, Element, Kind, Layout, Pane};

use crate::form_view::FormView;
use crate::studio::StudioRef;

/// Least width the page itself keeps before the pane at the end covers it, pixels.
const MAIN_WIDTH: i32 = 240;

/// Narrowest and widest pane, pixels.
const PANE_WIDTHS: (i32, i32) = (200, 900);

/// Room a pane needs around its form, pixels.
const PANE_MARGINS: i32 = 24;

/// Width of what is dragged to make the pane at the end wider, pixels.
const HANDLE_WIDTH: i32 = 8;

/// Room between the groups of a tool bar, and between its lines, pixels.
const TOOL_SPACING: i32 = 18;
const TOOL_LINE_SPACING: i32 = 6;

/// Height a list of findings below the page starts with, pixels.
const BOTTOM_HEIGHT: i32 = 160;

/// Time after the last move of a divider before its place is written down.
const SETTLE: Duration = Duration::from_millis(600);

/// The settings of a page's panes: their widths, and whether those at the end are hidden.
const PANE_SETTING: &str = "carnelian/pane/";
const START_WIDTH: &str = "start";
const END_WIDTH: &str = "end";
const END_HIDDEN: &str = "hidden";

/// A pane's form and the title above it.
struct PaneView {
   widget: gtk::Box,
   title: gtk::Label,
   form: FormView,
}

/// A page's widgets. They stay while the page shows the same panes.
pub struct PageView {
   /// What goes into the window.
   pub widget: adw::BreakpointBin,
   /// The pane at the end beside everything else.
   pub split: adw::OverlaySplitView,
   studio: StudioRef,
   /// The page's name in the settings.
   name: String,
   tools: adw::WrapBox,
   tool_forms: RefCell<Vec<FormView>>,
   start: gtk::Paned,
   middle: gtk::Paned,
   end: gtk::Box,
   main: FormView,
   foot: FormView,
   panes: RefCell<HashMap<String, Rc<PaneView>>>,
   /// The panes that are arranged now.
   arranged: RefCell<Vec<(String, Dock)>>,
   /// From here on there is too little room for the pane at the end.
   narrow: adw::Breakpoint,
   /// Whether the user wants the pane at the end where there is room for it.
   wants_end: Cell<bool>,
   end_width: Cell<i32>,
   start_width: Cell<i32>,
   settling: RefCell<Option<glib::SourceId>>,
}

/// Widgets below each other, each but the last divided from what follows by a line that can be moved.
fn stacked(widgets: &[gtk::Widget]) -> Option<gtk::Widget> {
   let (last, before) = widgets.split_last()?;
   let mut rest = last.clone();

   for widget in before.iter().rev() {
      let paned = gtk::Paned::builder()
         .orientation(gtk::Orientation::Vertical)
         .start_child(widget)
         .end_child(&rest)
         .shrink_start_child(false)
         .shrink_end_child(false)
         .vexpand(true)
         .build();
      rest = paned.upcast();
   }

   Some(rest)
}

/// Takes a pane out of where it was arranged.
fn take_out(widget: &gtk::Widget) {
   let Some(parent) = widget.parent() else {
      return;
   };

   if let Some(paned) = parent.downcast_ref::<gtk::Paned>() {
      if paned.start_child().as_ref() == Some(widget) {
         paned.set_start_child(gtk::Widget::NONE);
      } else {
         paned.set_end_child(gtk::Widget::NONE);
      }
   } else if let Some(holder) = parent.downcast_ref::<gtk::Box>() {
      holder.remove(widget);
   }
}

/// A form that has room around it: what is no container gets one.
fn contained(form: &Element) -> Element {
   if matches!(
      form.kind,
      Kind::Column | Kind::Scroll | Kind::Split | Kind::Tabs | Kind::Section | Kind::Group
   ) {
      return form.clone();
   }

   let mut form = form.clone();
   form.grows = true;
   Element::group(Kind::Column, format!("{}.holder", form.id), vec![form])
}

/// Scrolls a form that needs more room than there is; the window never grows with it.
fn scrolled(form: &FormView) -> gtk::ScrolledWindow {
   gtk::ScrolledWindow::builder()
      .child(&form.widget)
      .vexpand(true)
      .hexpand(true)
      .build()
}

impl PaneView {
   fn new(studio: &StudioRef, is_below: bool) -> Rc<Self> {
      let title = gtk::Label::builder()
         .xalign(0.0)
         .ellipsize(gtk::pango::EllipsizeMode::End)
         .css_classes(["heading", "pane-title"])
         .build();
      let form = FormView::native(studio);
      let scroller = scrolled(&form);
      scroller.set_hscrollbar_policy(gtk::PolicyType::Never);

      if is_below {
         scroller.set_min_content_height(BOTTOM_HEIGHT);
      }

      let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
      widget.append(&title);
      widget.append(&scroller);
      Rc::new(Self { widget, title, form })
   }

   fn show(&self, pane: &Pane) {
      self.title.set_label(&pane.title);
      self.title.set_visible(!pane.title.is_empty());
      self
         .title
         .set_tooltip_text(Some(&pane.tip).filter(|tip| !tip.is_empty()).map(String::as_str));
      self.form.show(&contained(&pane.form));
   }
}

impl PageView {
   /// The view of a page; `name` is the page's place in the settings.
   pub fn new(studio: &StudioRef, name: &str) -> Rc<Self> {
      let tools = adw::WrapBox::builder()
         .child_spacing(TOOL_SPACING)
         .line_spacing(TOOL_LINE_SPACING)
         .css_classes(["toolbar", "page-tools"])
         .build();
      let main = FormView::native(studio);
      let foot = FormView::native(studio);
      foot.widget.add_css_class("page-foot");
      let middle = gtk::Paned::builder()
         .orientation(gtk::Orientation::Vertical)
         .start_child(&scrolled(&main))
         .resize_end_child(false)
         .shrink_start_child(false)
         .shrink_end_child(false)
         .build();
      let start = gtk::Paned::builder()
         .orientation(gtk::Orientation::Horizontal)
         .end_child(&middle)
         .resize_start_child(false)
         .shrink_start_child(false)
         .shrink_end_child(false)
         .vexpand(true)
         .build();
      let handle = gtk::Box::builder()
         .width_request(HANDLE_WIDTH)
         .css_classes(["pane-handle"])
         .build();
      handle.set_cursor_from_name(Some("col-resize"));
      let end = gtk::Box::new(gtk::Orientation::Horizontal, 0);
      end.append(&handle);
      let split = adw::OverlaySplitView::builder()
         .content(&start)
         .sidebar(&end)
         .sidebar_position(gtk::PackType::End)
         .pin_sidebar(true)
         .show_sidebar(false)
         .vexpand(true)
         .build();
      let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
      body.append(&tools);
      body.append(&split);
      body.append(&foot.widget);
      let widget = adw::BreakpointBin::builder()
         .child(&body)
         .width_request(1)
         .height_request(1)
         .build();
      let narrow = adw::Breakpoint::new(narrower_than(MAIN_WIDTH));
      narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
      widget.add_breakpoint(narrow.clone());
      let view = Rc::new(Self {
         widget,
         split,
         studio: studio.clone(),
         name: name.replace('\u{1F}', "/"),
         tools,
         tool_forms: RefCell::default(),
         start,
         middle,
         end,
         main,
         foot,
         panes: RefCell::default(),
         arranged: RefCell::default(),
         narrow,
         wants_end: Cell::new(true),
         end_width: Cell::default(),
         start_width: Cell::default(),
         settling: RefCell::default(),
      });
      view.wants_end.set(view.setting(END_HIDDEN).is_none());
      view.connect(&handle);
      view
   }

   fn connect(self: &Rc<Self>, handle: &gtk::Box) {
      // The pane at the end goes away where there is no room for it beside the page, and comes back with the room.
      let weak = Rc::downgrade(self);
      self.split.connect_collapsed_notify(move |split| {
         if let Some(view) = weak.upgrade() {
            let has_panes = view.has_end();
            split.set_show_sidebar(has_panes && !split.is_collapsed() && view.wants_end.get());
         }
      });
      let weak = Rc::downgrade(self);
      self.start.connect_position_notify(move |paned| {
         if let Some(view) = weak
            .upgrade()
            .filter(|view| paned.start_child().is_some() && view.start_width.get() > 0)
         {
            view.start_width.set(paned.position());
            view.settle();
         }
      });
      let drag = gtk::GestureDrag::new();
      let weak = Rc::downgrade(self);
      drag.connect_drag_update(move |gesture, _, _| {
         // The handle moves with the edge, so only the place in the window tells how far the mouse went.
         let moved = weak.upgrade().and_then(|view| {
            let (start_x, start_y) = gesture.start_point()?;
            let (by, _) = gesture.offset()?;
            let handle = gesture.widget()?;
            let now = x_in(&handle, &view.widget, start_x + by, start_y)?;
            Some((view, now))
         });

         if let Some((view, now)) = moved {
            let most = PANE_WIDTHS.1.min(view.room_beside(view.start_width.get()));
            let width = view.widget.width() - now as i32;
            view.set_end_width(width.clamp(PANE_WIDTHS.0, most.max(PANE_WIDTHS.0)));
            view.settle();
         }
      });
      drag.set_button(gdk::BUTTON_PRIMARY);
      handle.add_controller(drag);
   }

   fn setting(&self, what: &str) -> Option<String> {
      let key = format!("{PANE_SETTING}{}/{what}", self.name);
      self.studio.read(|window| window.settings().text(&key))
   }

   fn set_setting(&self, what: &str, value: &str) {
      let key = format!("{PANE_SETTING}{}/{what}", self.name);
      self.studio.read(|window| window.settings().set_text(&key, value));
   }

   fn width_setting(&self, what: &str, usual: i32) -> i32 {
      let known = self.setting(what).and_then(|width| width.parse().ok());
      known.map_or(usual, |width: i32| width.clamp(PANE_WIDTHS.0, PANE_WIDTHS.1))
   }

   /// Writes the widths down once the user is done.
   fn settle(self: &Rc<Self>) {
      if let Some(waiting) = self.settling.take() {
         waiting.remove();
      }

      let weak = Rc::downgrade(self);
      let timer = glib::timeout_add_local_once(SETTLE, move || {
         if let Some(view) = weak.upgrade() {
            view.settling.take();
            view.keep_room();

            for (what, width) in [
               (START_WIDTH, view.start_width.get()),
               (END_WIDTH, view.end_width.get()),
            ] {
               if width > 0 {
                  view.set_setting(what, &width.to_string());
               }
            }

            view.fit();
         }
      });
      self.settling.replace(Some(timer));
   }

   /// The most a pane can take when the one at the other side has a width and the page still is beside them. Where the
   /// pane at the end covers the page, it can take the whole width.
   fn room_beside(&self, other: i32) -> i32 {
      let taken = if self.split.is_collapsed() {
         HANDLE_WIDTH
      } else {
         other + MAIN_WIDTH
      };
      self.widget.width() - taken
   }

   /// A pane at the start that was made too wide gives the page its room back: the one at the end would go away.
   fn keep_room(&self) {
      let most = self.room_beside(self.end_width.get()).max(PANE_WIDTHS.0);
      let is_beside = self.has_end() && self.split.shows_sidebar() && !self.split.is_collapsed();

      if is_beside && self.start_width.get() > most {
         self.start_width.set(most);
         self.start.set_position(most);
      }
   }

   fn set_end_width(&self, width: i32) {
      self.end_width.set(width);
      let width = f64::from(width);

      // The narrowest is never wider than the widest in between.
      self
         .split
         .set_min_sidebar_width(f64::from(PANE_WIDTHS.0).min(width));
      self.split.set_max_sidebar_width(width);
      self.split.set_min_sidebar_width(width);
   }

   /// Sets from which width on the pane at the end covers the page.
   fn fit(&self) {
      let sides = self.start_width.get() + self.end_width.get();
      let needed = if self.has_end() { sides + MAIN_WIDTH } else { 1 };
      self.narrow.set_condition(Some(&narrower_than(needed - 1)));
   }

   /// Whether there is a pane at the end.
   pub fn has_end(&self) -> bool {
      self.arranged.borrow().iter().any(|(_, dock)| *dock == Dock::End)
   }

   /// Notes whether the user wants the pane at the end.
   pub fn note_end(&self, is_shown: bool) {
      if !self.split.is_collapsed() && self.has_end() && self.wants_end.replace(is_shown) != is_shown {
         self.set_setting(END_HIDDEN, if is_shown { "" } else { "true" });
      }
   }

   /// Shows a page.
   pub fn show(self: &Rc<Self>, layout: &Layout) {
      self.show_tools(&layout.tools);
      let wanted: Vec<(String, Dock)> = layout
         .panes
         .iter()
         .map(|pane| (pane.id.clone(), pane.dock))
         .collect();

      if *self.arranged.borrow() != wanted {
         self.arrange(&layout.panes);
      }

      let panes = self.panes.borrow().clone();

      for pane in &layout.panes {
         if let Some(view) = panes.get(&pane.id) {
            view.show(pane);
         }
      }

      self.main.show(&contained(&layout.main));
      self
         .foot
         .widget
         .set_visible(layout.foot.iter().any(|remark| !remark.label.is_empty()));
      self
         .foot
         .show(&Element::group(Kind::Row, "foot", layout.foot.clone()));
   }

   /// Shows the tool bar: groups of tools beside each other, in lines where there is little room.
   fn show_tools(&self, tools: &[Element]) {
      let mut forms = self.tool_forms.borrow_mut();

      while forms.len() > tools.len() {
         if let Some(gone) = forms.pop() {
            self.tools.remove(&gone.widget);
         }
      }

      while forms.len() < tools.len() {
         let form = FormView::native(&self.studio);
         form.widget.set_hexpand(false);
         self.tools.append(&form.widget);
         forms.push(form);
      }

      forms.iter().zip(tools).for_each(|(form, row)| form.show(row));
      self.tools.set_visible(!tools.is_empty());
   }

   /// Puts the panes into their places. Those that stay keep their controls.
   fn arrange(self: &Rc<Self>, panes: &[Pane]) {
      let mut known = self.panes.take();

      for pane in known.values() {
         take_out(pane.widget.upcast_ref());
      }

      let (mut at_start, mut at_end, mut below) = (Vec::new(), Vec::new(), Vec::new());
      let (mut start_width, mut end_width) = (0, 0);

      for pane in panes {
         let view = known
            .remove(&pane.id)
            .unwrap_or_else(|| PaneView::new(&self.studio, pane.dock == Dock::Bottom));
         let widget: gtk::Widget = view.widget.clone().upcast();

         match pane.dock {
            Dock::Start => {
               at_start.push(widget);
               start_width = start_width.max(pane.width + PANE_MARGINS);
            }
            Dock::End => {
               at_end.push(widget);
               end_width = end_width.max(pane.width + PANE_MARGINS);
            }
            Dock::Bottom => below.push(widget),
         }

         self.panes.borrow_mut().insert(pane.id.clone(), view);
      }

      let ids = panes.iter().map(|pane| (pane.id.clone(), pane.dock));
      self.arranged.replace(ids.collect());

      // The place of the line is noted only while there is a pane.
      self.start_width.set(0);
      self.start.set_start_child(stacked(&at_start).as_ref());

      if start_width > 0 {
         let width = self.width_setting(START_WIDTH, start_width);
         self.start.set_position(width);
         self.start_width.set(width);
      }

      self.middle.set_end_child(stacked(&below).as_ref());

      if let Some(old) = self
         .end
         .last_child()
         .filter(|last| Some(last) != self.end.first_child().as_ref())
      {
         self.end.remove(&old);
      }

      if let Some(all) = stacked(&at_end) {
         all.set_hexpand(true);
         self.end.append(&all);
         self.set_end_width(self.width_setting(END_WIDTH, end_width));
      }

      self.fit();
      let is_shown = self.has_end() && self.wants_end.get() && !self.split.is_collapsed();
      self.split.set_show_sidebar(is_shown);
      self.split.set_enable_show_gesture(self.has_end());
   }

   /// All forms of the page.
   fn forms(&self, mut action: impl FnMut(&FormView)) {
      self.tool_forms.borrow().iter().for_each(&mut action);
      self.panes.borrow().values().for_each(|pane| action(&pane.form));
      action(&self.main);
      action(&self.foot);
   }

   /// Shows what follows the mouse.
   pub fn follow_mouse(&self, elements: &[Element]) {
      self.forms(|form| form.update(elements));
   }

   /// Gives the page what the user typed into a field and did not leave yet.
   pub fn commit(&self) {
      self.forms(FormView::commit);
   }
}

/// A condition for a width, pixels.
fn narrower_than(width: i32) -> adw::BreakpointCondition {
   adw::BreakpointCondition::new_length(
      adw::BreakpointConditionLengthType::MaxWidth,
      f64::from(width),
      adw::LengthUnit::Px,
   )
}

/// Where a point of a widget is in another one, from the start.
fn x_in(from: &gtk::Widget, to: &impl IsA<gtk::Widget>, x: f64, y: f64) -> Option<f32> {
   let point = gtk::graphene::Point::new(x as f32, y as f32);
   from.compute_point(to, &point).map(|point| point.x())
}
