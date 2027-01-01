//! Makes the controls that hold a value: buttons, check boxes, choices, numbers and texts.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib, pango};
use studio_core::studio::{Choice, Element, Input, Kind};

use crate::cells::class_of;
use crate::code_view::CodeView;
use crate::form_view::Shared;
use crate::native::icons::{icon_in_form, show_icon};
use crate::suggestions::Suggestions;

/// Pixels between controls.
const SPACING: i32 = 6;

/// Height of an editor of several lines, pixels.
const LINES_HEIGHT: i32 = 120;

/// Smallest width of a slider, pixels.
const SLIDER_WIDTH: i32 = 200;

/// Most letters a drop-down makes room for.
pub const CHOICE_LETTERS: i32 = 14;

/// Letters of an option the form shows; longer ones are whole in the list only.
const MOST_CHOICE_LETTERS: i32 = 26;

/// Fewest and most letters a number makes room for.
const NUMBER_LETTERS: (i32, i32) = (3, 11);

/// The value of what is on.
const TRUE: &str = "true";

fn labels(choices: &[Choice]) -> gtk::StringList {
   gtk::StringList::new(
      &choices
         .iter()
         .map(|choice| choice.label.as_str())
         .collect::<Vec<_>>(),
   )
}

/// Whether an option is longer than the form shows. Those are cut off there and whole in the list: a form is never
/// wider for them.
fn has_long(options: &gtk::StringList) -> bool {
   let mut texts = (0..options.n_items()).filter_map(|at| options.string(at));
   texts.any(|text| text.chars().count() > MOST_CHOICE_LETTERS as usize)
}

/// Shows an option's text. `is_short`: cut off where it is long, for the chosen one; else with a check mark.
fn option_factory(is_short: bool) -> gtk::SignalListItemFactory {
   let factory = gtk::SignalListItemFactory::new();
   factory.connect_setup(move |_, item| {
      let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
         return;
      };
      let label = gtk::Label::builder().xalign(0.0).hexpand(true).build();
      let row = gtk::Box::new(gtk::Orientation::Horizontal, SPACING);
      row.append(&label);

      if is_short {
         label.set_ellipsize(gtk::pango::EllipsizeMode::End);
         label.set_max_width_chars(MOST_CHOICE_LETTERS);
      } else {
         let check = gtk::Image::from_icon_name("object-select-symbolic");
         item
            .bind_property("selected", &check, "opacity")
            .transform_to(|_, is_chosen: bool| Some(if is_chosen { 1.0_f64 } else { 0.0 }))
            .sync_create()
            .build();
         row.append(&check);
      }

      item.set_child(Some(&row));
   });
   factory.connect_bind(|_, item| {
      let item = item.downcast_ref::<gtk::ListItem>();
      let text = item
         .and_then(|item| item.item())
         .and_downcast::<gtk::StringObject>();
      let label = item
         .and_then(|item| item.child())
         .and_then(|row| row.first_child());

      if let (Some(text), Some(label)) = (text, label.and_downcast::<gtk::Label>()) {
         label.set_label(&text.string());
      }
   });
   factory
}

/// What a number shows beside its value or instead of its lowest one.
#[derive(Clone, Default)]
struct NumberWords {
   digits: Rc<Cell<usize>>,
   lowest_text: Rc<RefCell<String>>,
   unit: Rc<RefCell<String>>,
}

impl NumberWords {
   /// Takes an element's words. Tells whether they are others than before.
   fn set(&self, shown: &Element) -> bool {
      let lowest_text = self.lowest_text.replace(shown.lowest_text.clone());
      let unit = self.unit.replace(shown.unit.clone());
      let digits = self.digits.replace(shown.digits as usize);
      lowest_text != shown.lowest_text || unit != shown.unit || digits != shown.digits as usize
   }

   /// A number as the page reads it.
   fn text_of(&self, number: f64) -> String {
      match self.digits.get() {
         0 => (number as i64).to_string(),
         // Adding nothing makes -0 a plain 0.
         digits => format!("{:.digits$}", number + 0.0),
      }
   }

   /// A limit or a step, which count in the last digit.
   fn number_of(&self, last_digits: i64) -> f64 {
      const BASE: f64 = 10.0;
      last_digits as f64 / BASE.powi(self.digits.get() as i32)
   }

   /// Writes the value into a field.
   fn show(&self, value: &gtk::Adjustment, field: &impl IsA<gtk::Editable>) -> glib::Propagation {
      let lowest_text = self.lowest_text.borrow();
      let is_lowest = value.value() <= value.lower() && !lowest_text.is_empty();
      let text = if is_lowest {
         lowest_text.clone()
      } else {
         format!("{}{}", self.text_of(value.value()), self.unit.borrow())
      };

      if field.text() != text {
         field.set_text(&text);
      }

      glib::Propagation::Stop
   }

   /// The value a field's text means; nothing for a text the field reads itself.
   fn read(&self, value: &gtk::Adjustment, text: &str) -> Option<Result<f64, ()>> {
      let text = text.trim();

      if !text.is_empty() && text == self.lowest_text.borrow().trim() {
         return Some(Ok(value.lower()));
      }

      let unit = self.unit.borrow();
      let digits = text.strip_suffix(unit.trim()).unwrap_or(text).trim();

      if self.digits.get() == 0 {
         return Some(digits.parse::<i64>().map(|number| number as f64).map_err(drop));
      }

      let number = digits.replace(',', ".").parse::<f64>().map_err(drop);
      let shown = number.map(|number| self.text_of(number));
      Some(shown.and_then(|text| text.parse().map_err(drop)))
   }
}

/// A text editor's scroller with room for a hint over it, and what sets the hint. It shows while the editor is empty.
fn hinted(
   view: &impl IsA<gtk::TextView>,
   scroller: &impl IsA<gtk::Widget>,
) -> (gtk::Overlay, impl Fn(&str) + 'static) {
   let label = gtk::Label::builder()
      .xalign(0.0)
      .wrap(true)
      .halign(gtk::Align::Start)
      .valign(gtk::Align::Start)
      .can_target(false)
      .css_classes(["dim-label", "hint"])
      .visible(false)
      .build();
   let overlay = gtk::Overlay::builder().child(scroller).build();
   overlay.add_overlay(&label);
   let buffer = view.buffer();
   let shown = label.clone();
   buffer.connect_changed(move |buffer| {
      shown.set_visible(buffer.char_count() == 0 && !shown.text().is_empty());
   });
   let set = move |hint: &str| {
      label.set_text(hint);
      label.set_visible(buffer.char_count() == 0 && !hint.is_empty());
   };
   (overlay, set)
}

fn hex(color: gdk::RGBA) -> String {
   let channel = |value: f32| (value * f32::from(u8::MAX)).round() as u8;
   format!(
      "#{:02x}{:02x}{:02x}",
      channel(color.red()),
      channel(color.green()),
      channel(color.blue())
   )
}

/// How a control is told what to show. The second value tells that the user is typing and the page knows no other text:
/// then what is typed stays.
pub type Update = Box<dyn Fn(&Element, bool)>;

/// How a control is asked for its value.
pub type Read = Box<dyn Fn() -> String>;

/// A control while it is made: how it shows a value and gives it back.
pub struct Control {
   /// What goes into the form.
   pub widget: gtk::Widget,
   /// The box that holds the elements inside.
   pub body: Option<gtk::Box>,
   /// Shows an element's value.
   pub update: Update,
   /// Gives the value the control holds.
   pub read: Option<Read>,
}

impl Control {
   /// A control that shows what the page says.
   pub fn new(widget: &impl IsA<gtk::Widget>, update: impl Fn(&Element) + 'static) -> Self {
      Self::typed(widget, move |element, _| update(element))
   }

   /// A control the user types in.
   fn typed(widget: &impl IsA<gtk::Widget>, update: impl Fn(&Element, bool) + 'static) -> Self {
      Self {
         widget: widget.clone().upcast(),
         body: None,
         update: Box::new(update),
         read: None,
      }
   }

   /// The control with a way to read its value.
   pub fn reading(mut self, read: impl Fn() -> String + 'static) -> Self {
      self.read = Some(Box::new(read));
      self
   }

   /// The control with a box for the elements inside.
   pub fn holding(mut self, body: &gtk::Box) -> Self {
      self.body = Some(body.clone());
      self
   }
}

impl Shared {
   /// A button, or one that stays down.
   pub fn make_button(self: &Rc<Self>, element: &Element) -> Control {
      let (shared, id) = (Rc::downgrade(self), element.id.clone());
      let press = move || {
         if let Some(shared) = shared.upgrade().filter(|shared| !shared.is_filling.get()) {
            shared.studio.input(&id, Input::Press);
         }
      };

      if element.kind == Kind::Button {
         let button = gtk::Button::new();
         button.connect_clicked(move |_| press());
         let is_native = self.is_native;
         return Control::new(&button.clone(), move |shown| {
            match icon_in_form(shown).filter(|_| is_native) {
               Some(icon) => show_icon(&button, icon, &shown.label, &shown.tip),
               None => button.set_label(&shown.label),
            }
         });
      }

      // The page decides which button stays down; it shows its answer right after the click.
      let button = gtk::ToggleButton::builder().css_classes(["flat"]).build();
      button.connect_clicked(move |_| press());
      let update = {
         let (button, is_native) = (button.clone(), self.is_native);
         move |shown: &Element| {
            match icon_in_form(shown).filter(|_| is_native) {
               Some(icon) => show_icon(&button, icon, &shown.label, &shown.tip),
               None => button.set_label(&shown.label),
            }

            button.set_active(shown.value == TRUE);
         }
      };
      Control::new(&button, update)
   }

   /// A check box; `is_row`: a row of a boxed list with a switch.
   pub fn make_check(self: &Rc<Self>, element: &Element, is_row: bool) -> Control {
      let (shared, id) = (Rc::downgrade(self), element.id.clone());
      let send = move |value: bool| {
         if let Some(shared) = shared.upgrade() {
            shared.send(&id, value.to_string());
         }
      };

      if is_row {
         let row = adw::SwitchRow::builder().use_markup(false).title_lines(0).build();
         row.connect_active_notify(move |row| send(row.is_active()));
         let (shown_row, read_row) = (row.clone(), row.clone());
         let update = move |shown: &Element| {
            shown_row.set_title(&shown.label);
            shown_row.set_active(shown.value == TRUE);
         };
         return Control::new(&row, update).reading(move || read_row.is_active().to_string());
      }

      let check = gtk::CheckButton::new();
      check.connect_toggled(move |check| send(check.is_active()));
      let (shown_check, read_check) = (check.clone(), check.clone());
      let update = move |shown: &Element| {
         shown_check.set_label(Some(&shown.label));
         shown_check.set_active(shown.value == TRUE);
      };
      Control::new(&check, update).reading(move || read_check.is_active().to_string())
   }

   /// A drop-down list.
   pub fn make_choice(self: &Rc<Self>, element: &Element, is_row: bool) -> Control {
      let choices: Rc<RefCell<Vec<Choice>>> = Rc::default();
      let (shared, id, known) = (Rc::downgrade(self), element.id.clone(), choices.clone());
      let send = move |at: u32| {
         let key = known.borrow().get(at as usize).map(|choice| choice.key.clone());

         if let (Some(shared), Some(key)) = (shared.upgrade(), key) {
            shared.send(&id, key);
         }
      };
      let known = choices.clone();
      let key_at = move |at: u32| {
         known
            .borrow()
            .get(at as usize)
            .map(|choice| choice.key.clone())
            .unwrap_or_default()
      };

      // Fills a drop-down and tells which option is chosen.
      let strange: RefCell<Option<String>> = RefCell::default();
      let place = move |shown: &Element, set_model: &dyn Fn(&gtk::StringList)| {
         let at = shown.choices.iter().position(|choice| choice.key == shown.value);

         // A drop-down always shows one of its options, so a value that is none of them stands below them.
         let other = at.is_none().then(|| shown.value.clone());

         if *choices.borrow() != shown.choices || *strange.borrow() != other {
            choices.replace(shown.choices.clone());
            let model = labels(&shown.choices);
            other.iter().for_each(|value| model.append(value));
            strange.replace(other);
            set_model(&model);
         }

         at.unwrap_or(shown.choices.len()) as u32
      };

      if is_row {
         let row = adw::ComboRow::builder().use_markup(false).build();
         row.connect_selected_notify(move |row| send(row.selected()));
         let (shown_row, read_row) = (row.clone(), row.clone());
         let update = move |shown: &Element| {
            shown_row.set_title(&shown.label);
            let at = place(shown, &|model| {
               if has_long(model) {
                  shown_row.set_factory(Some(&option_factory(true)));
                  shown_row.set_list_factory(Some(&option_factory(false)));
               }

               shown_row.set_model(Some(model));
            });
            shown_row.set_selected(at);
         };
         return Control::new(&row, update).reading(move || key_at(read_row.selected()));
      }

      let list = gtk::DropDown::builder().valign(gtk::Align::Center).build();
      list.connect_selected_notify(move |list| send(list.selected()));
      let (shown_list, read_list) = (list.clone(), list.clone());
      let update = move |shown: &Element| {
         let at = place(shown, &|model| {
            if has_long(model) {
               shown_list.set_factory(Some(&option_factory(true)));
               shown_list.set_list_factory(Some(&option_factory(false)));
            }

            shown_list.set_model(Some(model));
         });
         shown_list.set_selected(at);
      };
      self
         .beside_label(element, &list, move |shown, _| update(shown))
         .reading(move || key_at(read_list.selected()))
   }

   /// A whole number, or one with digits after the point.
   pub fn make_number(self: &Rc<Self>, element: &Element, is_row: bool) -> Control {
      let adjustment = gtk::Adjustment::new(0.0, 0.0, 1.0, 1.0, 8.0, 0.0);
      let words = NumberWords::default();
      let (shared, id, sent_words) = (Rc::downgrade(self), element.id.clone(), words.clone());
      adjustment.connect_value_changed(move |adjustment| {
         if let Some(shared) = shared.upgrade() {
            shared.send(&id, sent_words.text_of(adjustment.value()));
         }
      });
      let (shown_number, read_number) = (adjustment.clone(), adjustment.clone());
      let (set_words, value_words) = (words.clone(), words.clone());
      let set = move |shown: &Element, is_typing: bool| {
         shown_number.set_lower(set_words.number_of(shown.lowest));
         shown_number.set_upper(set_words.number_of(shown.highest));
         shown_number.set_step_increment(set_words.number_of(shown.step.max(1)));

         if !is_typing {
            shown_number.set_value(shown.value.parse().unwrap_or_default());
         }
      };

      // What is typed counts once it is read, also before the field is left.
      if is_row {
         let row = adw::SpinRow::builder()
            .use_markup(false)
            .adjustment(&adjustment)
            .build();
         let (shown_row, read_row) = (row.clone(), row.clone());
         let (shown_words, read_words) = (words.clone(), words.clone());
         row.connect_output(move |row| shown_words.show(&row.adjustment(), row).into());
         row.connect_input(move |row| read_words.read(&row.adjustment(), &row.text()));
         let update = move |shown: &Element, is_typing: bool| {
            shown_row.set_title(&shown.label);
            let is_new = words.set(shown);
            shown_row.set_digits(shown.digits);
            set(shown, is_typing);

            if is_new && !is_typing {
               words.show(&shown_row.adjustment(), &shown_row);
            }
         };
         return Control::typed(&row, update).reading(move || {
            read_row.update();
            value_words.text_of(read_number.value())
         });
      }

      let spin = gtk::SpinButton::builder()
         .adjustment(&adjustment)
         .valign(gtk::Align::Center)
         .build();
      let (read_spin, wide_spin) = (spin.clone(), spin.clone());
      let (shown_words, read_words) = (words.clone(), words.clone());
      spin.connect_output(move |spin| shown_words.show(&spin.adjustment(), spin));
      spin.connect_input(move |spin| read_words.read(&spin.adjustment(), &spin.text()));
      let set = move |shown: &Element, is_typing: bool| {
         let is_new = words.set(shown);
         let long = |limit: i64| words.text_of(words.number_of(limit)).len();
         let letters = long(shown.highest).max(long(shown.lowest));
         let letters = (letters + shown.unit.chars().count()).max(shown.lowest_text.chars().count());
         wide_spin.set_width_chars((letters as i32).clamp(NUMBER_LETTERS.0, NUMBER_LETTERS.1));
         wide_spin.set_digits(shown.digits);
         set(shown, is_typing);

         if is_new && !is_typing {
            words.show(&wide_spin.adjustment(), &wide_spin);
         }
      };
      self.beside_label(element, &spin, set).reading(move || {
         read_spin.update();
         value_words.text_of(read_number.value())
      })
   }

   /// A color.
   pub fn make_color(self: &Rc<Self>, element: &Element, is_row: bool) -> Control {
      let dialog = gtk::ColorDialog::builder().with_alpha(false).build();
      let button = gtk::ColorDialogButton::builder()
         .dialog(&dialog)
         .valign(gtk::Align::Center)
         .build();
      let (shared, id) = (Rc::downgrade(self), element.id.clone());
      button.connect_rgba_notify(move |button| {
         if let Some(shared) = shared.upgrade() {
            shared.send(&id, hex(button.rgba()));
         }
      });
      let (shown_button, read_button) = (button.clone(), button.clone());
      let set = move |shown: &Element| {
         if let Ok(color) = gdk::RGBA::parse(&shown.value) {
            shown_button.set_rgba(&color);
         }
      };
      let read = move || hex(read_button.rgba());

      if is_row {
         let row = adw::ActionRow::builder()
            .use_markup(false)
            .activatable_widget(&button)
            .build();
         row.add_suffix(&button);
         let shown_row = row.clone();
         let update = move |shown: &Element| {
            shown_row.set_title(&shown.label);
            set(shown);
         };
         return Control::new(&row, update).reading(read);
      }

      self
         .beside_label(element, &button, move |shown, _| set(shown))
         .reading(read)
   }

   /// A line of text, with suggestions if the element has options.
   pub fn make_line(self: &Rc<Self>, element: &Element, is_row: bool) -> Control {
      let (shared, id) = (Rc::downgrade(self), element.id.clone());
      let send = move |text: glib::GString| {
         if let Some(shared) = shared.upgrade() {
            shared.send(&id, text.to_string());
         }
      };

      let (shared, id, takes_enter) = (Rc::downgrade(self), element.id.clone(), element.takes_enter);
      let enter = move |text: glib::GString| match shared.upgrade() {
         Some(shared) if takes_enter => shared.enter(&id, text.to_string()),
         Some(shared) => shared.send(&id, text.to_string()),
         None => {}
      };

      // A line is given to the page when it is left or on Enter: one undo step, not one per letter.
      let left = gtk::EventControllerFocus::new();

      if is_row {
         let row = adw::EntryRow::builder()
            .use_markup(false)
            .activates_default(!self.is_live)
            .build();
         let (leave, chosen) = (row.downgrade(), send.clone());
         row.connect_entry_activated(move |row| enter(row.text()));
         left.connect_leave(move |_| leave.upgrade().into_iter().for_each(|row| send(row.text())));
         row.add_controller(left);
         let suggestions = suggests(element).then(|| {
            let made = Suggestions::new(&row, move |text| chosen(text.into()));
            row.add_suffix(&made.button);
            made
         });
         let (shown_row, read_row) = (row.clone(), row.clone());
         // The row's title is what it shows while it is empty: the hint stands in it then.
         let titles: Rc<RefCell<(String, String)>> = Rc::default();
         let known = titles.clone();
         let entitle = move |row: &adw::EntryRow| {
            let (label, hint) = &*known.borrow();
            let is_hinted = row.text().is_empty() && !hint.is_empty();
            row.set_title(&if is_hinted {
               format!("{label} ({hint})")
            } else {
               label.clone()
            });
         };
         let retitle = entitle.clone();
         row.connect_changed(move |row| retitle(row));
         let update = move |shown: &Element, is_typing: bool| {
            titles.replace((shown.label.clone(), shown.hint.clone()));
            show_line(&shown_row, suggestions.as_deref(), shown, is_typing);
            entitle(&shown_row);
         };
         return Control::typed(&row, update).reading(move || read_row.text().to_string());
      }

      let entry = gtk::Entry::builder()
         .valign(gtk::Align::Center)
         .activates_default(!self.is_live)
         .build();
      let (leave, chosen) = (entry.downgrade(), send.clone());
      entry.connect_activate(move |entry| enter(entry.text()));
      left.connect_leave(move |_| leave.upgrade().into_iter().for_each(|entry| send(entry.text())));
      entry.add_controller(left);
      let (shown_entry, read_entry) = (entry.clone(), entry.clone());

      if !suggests(element) {
         let update = move |shown: &Element, is_typing: bool| {
            shown_entry.set_placeholder_text(Some(&shown.hint));
            show_line(&shown_entry, None, shown, is_typing);
         };
         return self
            .beside_label(element, &entry, update)
            .reading(move || read_entry.text().to_string());
      }

      let suggestions = Suggestions::new(&entry, move |text| chosen(text.into()));
      let pair = gtk::Box::builder()
         .css_classes(["linked"])
         .valign(gtk::Align::Center)
         .build();
      entry.set_hexpand(true);
      pair.append(&entry);
      suggestions.button.remove_css_class("flat");
      pair.append(&suggestions.button);
      let update = move |shown: &Element, is_typing: bool| {
         shown_entry.set_placeholder_text(Some(&shown.hint));
         show_line(&shown_entry, Some(&suggestions), shown, is_typing);
      };
      self
         .beside_label(element, &pair, update)
         .reading(move || read_entry.text().to_string())
   }

   /// A whole number set by sliding.
   pub fn make_slider(self: &Rc<Self>, element: &Element) -> Control {
      let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 1.0);
      scale.set_draw_value(true);
      scale.set_value_pos(gtk::PositionType::Right);
      scale.set_digits(0);
      scale.set_size_request(SLIDER_WIDTH, -1);
      scale.set_hexpand(element.grows);
      let (shared, id) = (Rc::downgrade(self), element.id.clone());
      scale.connect_value_changed(move |scale| {
         if let Some(shared) = shared.upgrade() {
            shared.send(&id, (scale.value() as i64).to_string());
         }
      });
      let (shown_scale, read_scale) = (scale.clone(), scale.clone());
      let update = move |shown: &Element, _: bool| {
         shown_scale.set_range(shown.lowest as f64, shown.highest.max(shown.lowest + 1) as f64);
         shown_scale.set_value(shown.value.parse().unwrap_or_default());
      };
      self
         .beside_label(element, &scale, update)
         .reading(move || (read_scale.value() as i64).to_string())
   }

   /// Source text.
   pub fn make_code(self: &Rc<Self>, element: &Element) -> Control {
      let (shared, id) = (Rc::downgrade(self), element.id.clone());
      let code = CodeView::new(&self.studio, element, move |text| {
         if let Some(shared) = shared.upgrade() {
            shared.send(&id, text);
         }
      });
      let read = code.clone();
      let (widget, set_hint) = hinted(&read.view, &read.widget);
      let update = move |shown: &Element, is_typing: bool| {
         set_hint(&shown.hint);
         code.show(shown, is_typing);
      };
      let control = if element.is_single {
         // A line of code is as long as there is room for.
         let wide = element.clone().growing();
         self.beside_label(&wide, &widget, update)
      } else {
         self.under_label(element, &widget, update)
      };
      control.reading(move || read.text())
   }

   /// A line that filters.
   pub fn make_search(self: &Rc<Self>, element: &Element) -> Control {
      let entry = gtk::SearchEntry::builder()
         .placeholder_text(&element.label)
         .build();
      let (shared, id) = (Rc::downgrade(self), element.id.clone());
      entry.connect_search_changed(move |entry| {
         if let Some(shared) = shared.upgrade() {
            shared.send(&id, entry.text().to_string());
         }
      });
      entry.set_hexpand(true);
      Control::typed(&entry.clone(), move |shown, is_typing| {
         // A filter's own name stands in it while it is empty.
         let hint = if shown.hint.is_empty() {
            &shown.label
         } else {
            &shown.hint
         };
         entry.set_placeholder_text(Some(hint));

         if !is_typing && entry.text() != shown.value {
            entry.set_text(&shown.value);
         }
      })
   }

   /// Several lines of text.
   pub fn make_lines(self: &Rc<Self>, element: &Element) -> Control {
      let view = gtk::TextView::builder()
         .accepts_tab(false)
         .wrap_mode(gtk::WrapMode::WordChar)
         .left_margin(SPACING)
         .right_margin(SPACING)
         .top_margin(SPACING)
         .bottom_margin(SPACING)
         .build();
      let buffer = view.buffer();
      let read = move || {
         let (start, end) = buffer.bounds();
         buffer.text(&start, &end, true).to_string()
      };
      let left = gtk::EventControllerFocus::new();
      let (shared, id, text) = (Rc::downgrade(self), element.id.clone(), read.clone());
      left.connect_leave(move |_| {
         if let Some(shared) = shared.upgrade() {
            shared.send(&id, text());
         }
      });
      view.add_controller(left);

      if element.takes_enter {
         let keys = gtk::EventControllerKey::builder()
            .propagation_phase(gtk::PropagationPhase::Capture)
            .build();
         let (shared, id, text) = (Rc::downgrade(self), element.id.clone(), read.clone());
         keys.connect_key_pressed(move |_, key, _, held| {
            let is_enter = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter);

            match shared.upgrade() {
               Some(shared) if is_enter && held.contains(gdk::ModifierType::CONTROL_MASK) => {
                  shared.enter(&id, text());
                  glib::Propagation::Stop
               }
               _ => glib::Propagation::Proceed,
            }
         });
         view.add_controller(keys);
      }

      let scroller = gtk::ScrolledWindow::builder()
         .child(&view)
         .has_frame(true)
         .min_content_height(LINES_HEIGHT)
         .vexpand(element.grows)
         .build();
      let (holder, set_hint) = hinted(&view, &scroller);
      let shown_text = read.clone();
      let update = move |shown: &Element, is_typing: bool| {
         set_hint(&shown.hint);

         if !is_typing && shown_text() != shown.value {
            view.buffer().set_text(&shown.value);
         }
      };
      self.under_label(element, &holder, update).reading(read)
   }

   /// A control with its label beside it, if it has one.
   fn beside_label(
      &self,
      element: &Element,
      control: &impl IsA<gtk::Widget>,
      update: impl Fn(&Element, bool) + 'static,
   ) -> Control {
      control.set_hexpand(element.grows);

      if element.label.is_empty() {
         return Control::typed(control, update);
      }

      let label = gtk::Label::builder().mnemonic_widget(control).build();
      let pair = gtk::Box::new(gtk::Orientation::Horizontal, SPACING);
      pair.set_hexpand(element.grows);
      pair.append(&label);
      pair.append(control);
      Control::typed(&pair, move |shown, is_typing| {
         label.set_label(&shown.label);
         update(shown, is_typing);
      })
   }

   /// A control with its label above it, if it has one.
   pub fn under_label(
      &self,
      element: &Element,
      control: &impl IsA<gtk::Widget>,
      update: impl Fn(&Element, bool) + 'static,
   ) -> Control {
      if element.label.is_empty() {
         return Control::typed(control, update);
      }

      let label = gtk::Label::builder().xalign(0.0).mnemonic_widget(control).build();
      let pair = gtk::Box::new(gtk::Orientation::Vertical, SPACING);
      pair.append(&label);
      pair.append(control);
      Control::typed(&pair, move |shown, is_typing| {
         label.set_label(&shown.label);
         update(shown, is_typing);
      })
   }
}

/// Whether a line of text has something to suggest.
pub fn suggests(element: &Element) -> bool {
   element.kind == Kind::Line && !element.choices.is_empty()
}

/// Shows a line's text and suggestions.
fn show_line(
   line: &impl IsA<gtk::Editable>,
   suggestions: Option<&Suggestions>,
   shown: &Element,
   is_typing: bool,
) {
   if let Some(suggestions) = suggestions {
      suggestions.set_options(&shown.choices);
   }

   if is_typing || line.text() == shown.value {
      return;
   }

   match suggestions {
      Some(suggestions) => suggestions.fill(&shown.value),
      None => line.set_text(&shown.value),
   }
}

/// How much is done.
pub fn make_progress() -> Control {
   let bar = gtk::ProgressBar::builder()
      .show_text(true)
      .hexpand(true)
      .valign(gtk::Align::Center)
      .build();
   Control::new(&bar.clone(), move |shown| {
      const PERCENT: f64 = 100.0;
      bar.set_text(
         Some(&shown.label)
            .filter(|text| !text.is_empty())
            .map(String::as_str),
      );

      // Without a share the bar only moves.
      match shown.value.parse::<f64>() {
         Ok(share) => bar.set_fraction(share / PERCENT),
         Err(_) => bar.pulse(),
      }
   })
}

/// What is wrong, as a card that stands out; nothing while all is well.
pub fn make_problem() -> Control {
   let label = gtk::Label::builder()
      .xalign(0.0)
      .wrap(true)
      .wrap_mode(pango::WrapMode::WordChar)
      .width_chars(CHOICE_LETTERS)
      .hexpand(true)
      .selectable(true)
      .focusable(false)
      .build();
   let card = gtk::Box::builder()
      .spacing(SPACING)
      .css_classes(["card", "problem"])
      .build();
   let icon = gtk::Image::from_icon_name("dialog-warning-symbolic");
   icon.set_valign(gtk::Align::Start);
   card.append(&icon);
   card.append(&label);
   Control::new(&card.clone(), move |shown| {
      label.set_text(&shown.label);
      card.set_visible(!shown.label.is_empty());
   })
}

/// The classes of a text's tone and weight.
const TONES: [&str; 5] = ["dim-label", "error", "warning", "success", "heading"];

/// Text to read.
pub fn make_text(element: &Element) -> Control {
   let label = gtk::Label::builder()
      .xalign(0.0)
      .wrap(true)
      .wrap_mode(pango::WrapMode::WordChar)
      .width_chars(CHOICE_LETTERS)
      .selectable(matches!(element.kind, Kind::Text | Kind::Problem))
      .focusable(false)
      .build();

   match element.kind {
      Kind::Heading => label.add_css_class("heading"),
      Kind::Problem => label.add_css_class("error"),
      Kind::Note => label.set_css_classes(&["caption", "dim-label"]),
      _ => {}
   }

   Control::new(&label.clone(), move |shown| {
      label.set_text(&shown.label);
      label.set_visible(!shown.label.is_empty());

      if shown.kind == Kind::Text {
         TONES.iter().for_each(|tone| label.remove_css_class(tone));
         let bold = shown.is_bold.then_some("heading");
         let classes = class_of(shown.tone).into_iter().chain(bold);
         classes.for_each(|class| label.add_css_class(class));
      }
   })
}
