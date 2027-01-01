//! Suggestions below a line of text: what fits while the user types, and everything behind a button. Any other text can
//! still be typed.

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, glib};
use studio_core::studio::Choice;

/// Most height of the list, pixels.
const LIST_HEIGHT: i32 = 280;

/// Smallest width of the list, pixels.
const LIST_WIDTH: i32 = 220;

/// The suggestions of one line.
pub struct Suggestions {
   /// Opens the list with every suggestion.
   pub button: gtk::Button,
   entry: gtk::Editable,
   popover: gtk::Popover,
   options: gtk::StringList,
   filter: gtk::StringFilter,
   selection: gtk::SingleSelection,
   view: gtk::ListView,
   /// True while the text comes from the page or the list.
   is_filling: Cell<bool>,
}

impl Suggestions {
   /// Suggestions for a line. `choose` takes the chosen one.
   pub fn new(
      entry: &(impl IsA<gtk::Editable> + IsA<gtk::Widget>),
      choose: impl Fn(&str) + 'static,
   ) -> Rc<Self> {
      let options = gtk::StringList::new(&[]);
      let filter = gtk::StringFilter::builder()
         .expression(gtk::PropertyExpression::new(
            gtk::StringObject::static_type(),
            gtk::Expression::NONE,
            "string",
         ))
         .match_mode(gtk::StringFilterMatchMode::Substring)
         .ignore_case(true)
         .build();
      let shown = gtk::FilterListModel::new(Some(options.clone()), Some(filter.clone()));
      let selection = gtk::SingleSelection::builder()
         .model(&shown)
         .autoselect(false)
         .can_unselect(true)
         .build();
      let factory = gtk::SignalListItemFactory::new();
      factory.connect_setup(|_, item| {
         if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
            item.set_child(Some(&gtk::Label::builder().xalign(0.0).build()));
         }
      });
      factory.connect_bind(|_, item| {
         let item = item.downcast_ref::<gtk::ListItem>();
         let label = item.and_then(|item| item.child()).and_downcast::<gtk::Label>();
         let text = item
            .and_then(|item| item.item())
            .and_downcast::<gtk::StringObject>();

         if let (Some(label), Some(text)) = (label, text) {
            label.set_text(&text.string());
         }
      });
      let view = gtk::ListView::builder()
         .model(&selection)
         .factory(&factory)
         .single_click_activate(true)
         .css_classes(["navigation-sidebar", "dense-list"])
         .build();
      let scroller = gtk::ScrolledWindow::builder()
         .child(&view)
         .hscrollbar_policy(gtk::PolicyType::Never)
         .propagate_natural_height(true)
         .max_content_height(LIST_HEIGHT)
         .min_content_width(LIST_WIDTH)
         .build();
      let popover = gtk::Popover::builder()
         .child(&scroller)
         .position(gtk::PositionType::Bottom)
         .has_arrow(false)
         .autohide(false)
         .can_focus(false)
         .css_classes(["menu"])
         .build();
      popover.set_parent(entry);
      let parent = popover.clone();
      entry.connect_destroy(move |_| parent.unparent());
      let button = gtk::Button::builder()
         .icon_name("pan-down-symbolic")
         .css_classes(["flat"])
         .valign(gtk::Align::Center)
         .focusable(false)
         .tooltip_text("Suggestions")
         .build();
      let suggestions = Rc::new(Self {
         button,
         entry: entry.clone().upcast(),
         popover,
         options,
         filter,
         selection,
         view,
         is_filling: Cell::new(false),
      });
      suggestions.follow_user(entry.upcast_ref(), Rc::new(choose));
      suggestions
   }

   fn follow_user(self: &Rc<Self>, entry: &gtk::Widget, choose: Rc<dyn Fn(&str)>) {
      let weak = Rc::downgrade(self);
      self.entry.connect_changed(move |entry| {
         if let Some(own) = weak
            .upgrade()
            .filter(|own| !own.is_filling.get() && own.is_edited())
         {
            own.open(&entry.text());
         }
      });

      let weak = Rc::downgrade(self);
      self.button.connect_clicked(move |_| {
         if let Some(own) = weak.upgrade() {
            if own.popover.is_visible() {
               own.popover.popdown();
            } else {
               match own.entry.downcast_ref::<gtk::EditableLabel>() {
                  Some(label) => label.start_editing(),
                  None => {
                     own.entry.grab_focus();
                  }
               }

               own.open("");
            }
         }
      });

      let take = {
         let weak = Rc::downgrade(self);
         move |at: u32| {
            let Some(own) = weak.upgrade() else {
               return;
            };
            let text = own
               .selection
               .item(at)
               .and_downcast::<gtk::StringObject>()
               .map(|text| text.string());
            own.popover.popdown();

            if let Some(text) = text {
               own.fill(&text);
               own.entry.set_position(-1);
               choose(&text);
            }
         }
      };
      let taken = take.clone();
      self.view.connect_activate(move |_, at| taken(at));

      // The arrow keys walk through the list while the cursor stays in the line.
      let keys = gtk::EventControllerKey::builder()
         .propagation_phase(gtk::PropagationPhase::Capture)
         .build();
      let weak = Rc::downgrade(self);
      keys.connect_key_pressed(move |_, key, _, _| {
         let Some(own) = weak.upgrade().filter(|own| own.popover.is_visible()) else {
            return glib::Propagation::Proceed;
         };
         let count = own.selection.n_items();
         let at = own.selection.selected();
         let is_chosen = at != gtk::INVALID_LIST_POSITION;

         match key {
            gdk::Key::Down => own.walk(if is_chosen {
               (at + 1).min(count.saturating_sub(1))
            } else {
               0
            }),
            gdk::Key::Up => own.walk(if is_chosen { at.saturating_sub(1) } else { 0 }),
            gdk::Key::Return | gdk::Key::KP_Enter if is_chosen => take(at),
            gdk::Key::Escape => own.popover.popdown(),
            _ => return glib::Propagation::Proceed,
         }

         glib::Propagation::Stop
      });
      entry.add_controller(keys);

      let left = gtk::EventControllerFocus::new();
      let popover = self.popover.clone();
      left.connect_leave(move |_| popover.popdown());
      entry.add_controller(left);
   }

   fn walk(&self, at: u32) {
      self.selection.set_selected(at);
      self.view.scroll_to(at, gtk::ListScrollFlags::NONE, None);
   }

   /// Whether the user is in the line.
   fn is_edited(&self) -> bool {
      let focus = self.entry.root().and_then(|root| root.focus());
      focus.is_some_and(|focus| focus.is_ancestor(&self.entry))
   }

   /// Opens the list with what holds a text.
   fn open(&self, text: &str) {
      self.filter.set_search(Some(text));
      self.selection.set_selected(gtk::INVALID_LIST_POSITION);

      if self.selection.n_items() == 0 {
         self.popover.popdown();
      } else {
         self.popover.popup();
      }
   }

   /// Takes new suggestions.
   pub fn set_options(&self, choices: &[Choice]) {
      let known = self.options.n_items() as usize;
      let is_same = known == choices.len()
         && choices.iter().enumerate().all(|(i, choice)| {
            self
               .options
               .string(i as u32)
               .is_some_and(|text| text == choice.key.as_str())
         });

      if !is_same {
         let texts: Vec<&str> = choices.iter().map(|choice| choice.key.as_str()).collect();
         self.options.splice(0, known as u32, &texts);
      }
   }

   /// Shows the page's text without suggesting anything.
   pub fn fill(&self, text: &str) {
      if self.entry.text() != text {
         self.is_filling.set(true);
         self.entry.set_text(text);
         self.is_filling.set(false);
      }
   }
}
