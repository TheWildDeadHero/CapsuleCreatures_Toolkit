//! An editor for source text: GtkSourceView with the core's marks as colors and tips, and its words as suggestions.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, glib, pango};
use sourceview::prelude::*;
use studio_core::studio::{Element, Mark, MarkStyle};

use crate::completion::WordProvider;
use crate::studio::StudioRef;

/// Time after the last key until the page gets the text.
const TYPING_PAUSE: Duration = Duration::from_millis(400);

/// Columns a tab goes on.
const TAB_COLUMNS: u32 = 4;

/// Smallest height of the editor, pixels.
const SMALLEST_HEIGHT: i32 = 160;

/// Smallest height and width of an editor of one line, and the room around its text, pixels.
const LINE_HEIGHT: i32 = 32;
const LINE_WIDTH: i32 = 220;
const LINE_MARGIN: i32 = 7;

/// The styles, with their colors on a light and on a dark background (of GNOME's palette).
const STYLES: [(MarkStyle, &str, &str); 7] = [
   (MarkStyle::Keyword, "#1a5fb4", "#99c1f1"),
   (MarkStyle::Name, "#613583", "#dc8add"),
   (MarkStyle::Text, "#26a269", "#8ff0a4"),
   (MarkStyle::Number, "#9c4a00", "#ffbe6f"),
   (MarkStyle::Comment, "#5e5c64", "#9a9996"),
   (MarkStyle::Problem, "#c01c28", "#ff7b63"),
   (MarkStyle::Warning, "#e5a50a", "#f8e45c"),
];

/// A style's color on the desktop's light or dark background.
pub fn color_of(style: MarkStyle) -> &'static str {
   let is_dark = adw::StyleManager::default().is_dark();
   let found = STYLES.iter().find(|(own, ..)| *own == style);
   found.map_or("", |(_, light, dark)| if is_dark { dark } else { light })
}

/// Takes the text for the page.
type Give = Box<dyn Fn(String)>;

/// The editor.
pub struct CodeView {
   /// What goes into the window.
   pub widget: gtk::ScrolledWindow,
   /// The editor.
   pub view: sourceview::View,
   buffer: sourceview::Buffer,
   studio: StudioRef,
   id: String,
   is_single: bool,
   give: Give,
   tags: Vec<(MarkStyle, gtk::TextTag)>,
   marks: RefCell<Vec<Mark>>,
   /// Runs from the last key until the page gets the text.
   typed: RefCell<Option<glib::SourceId>>,
   revealed: Cell<u64>,
   /// True while the page's text is put in: the changes are not the user's.
   is_filling: Cell<bool>,
}

impl CodeView {
   /// An editor for an element. `give` takes the text shortly after the user stops typing.
   pub fn new(studio: &StudioRef, element: &Element, give: impl Fn(String) + 'static) -> Rc<Self> {
      let buffer = sourceview::Buffer::builder()
         .highlight_syntax(false)
         .enable_undo(false)
         .build();
      let view = sourceview::View::builder()
         .buffer(&buffer)
         .monospace(true)
         .show_line_numbers(!element.is_single)
         .highlight_current_line(!element.is_single)
         .accepts_tab(!element.is_single)
         .tab_width(TAB_COLUMNS)
         .has_tooltip(true)
         .build();
      let widget = gtk::ScrolledWindow::builder()
         .child(&view)
         .has_frame(true)
         .min_content_height(if element.is_single {
            LINE_HEIGHT
         } else {
            SMALLEST_HEIGHT
         })
         .hexpand(true)
         .vexpand(element.grows)
         .build();

      if element.is_single {
         view.set_top_margin(LINE_MARGIN);
         view.set_bottom_margin(LINE_MARGIN);
         view.set_left_margin(LINE_MARGIN);
         widget.set_size_request(LINE_WIDTH, LINE_HEIGHT);
         widget.set_policy(gtk::PolicyType::External, gtk::PolicyType::Never);
      }

      let tags = STYLES.map(|(style, ..)| {
         let tag = gtk::TextTag::new(None);

         match style {
            MarkStyle::Keyword => tag.set_weight(glib::translate::IntoGlib::into_glib(pango::Weight::Bold)),
            MarkStyle::Comment => tag.set_style(pango::Style::Italic),
            MarkStyle::Problem | MarkStyle::Warning => tag.set_underline(pango::Underline::Error),
            _ => {}
         }

         buffer.tag_table().add(&tag);
         (style, tag)
      });
      let code = Rc::new(Self {
         widget,
         view,
         buffer,
         studio: studio.clone(),
         id: element.id.clone(),
         is_single: element.is_single,
         give: Box::new(give),
         tags: tags.to_vec(),
         marks: RefCell::default(),
         typed: RefCell::default(),
         revealed: Cell::new(0),
         is_filling: Cell::new(false),
      });
      code.follow_colors();
      code.follow_user();
      code
   }

   /// Uses the desktop's light or dark colors, now and when they change.
   fn follow_colors(self: &Rc<Self>) {
      let manager = adw::StyleManager::default();
      let weak = Rc::downgrade(self);
      let apply = move |manager: &adw::StyleManager| {
         if let Some(code) = weak.upgrade() {
            code.use_colors(manager.is_dark());
         }
      };
      apply(&manager);
      manager.connect_dark_notify(apply);
   }

   fn use_colors(&self, is_dark: bool) {
      let scheme = if is_dark { "Adwaita-dark" } else { "Adwaita" };
      self
         .buffer
         .set_style_scheme(sourceview::StyleSchemeManager::default().scheme(scheme).as_ref());

      for ((style, tag), (_, light, dark)) in self.tags.iter().zip(STYLES) {
         let color = gdk::RGBA::parse(if is_dark { dark } else { light }).ok();

         match style {
            MarkStyle::Problem | MarkStyle::Warning => tag.set_underline_rgba(color.as_ref()),
            _ => tag.set_foreground_rgba(color.as_ref()),
         }
      }
   }

   fn follow_user(self: &Rc<Self>) {
      let weak = Rc::downgrade(self);
      self.buffer.connect_changed(move |_| {
         if let Some(code) = weak.upgrade().filter(|code| !code.is_filling.get()) {
            code.wait();
         }
      });

      let weak = Rc::downgrade(self);
      self.buffer.connect_cursor_position_notify(move |_| {
         if let Some(code) = weak
            .upgrade()
            .filter(|code| !code.is_filling.get() && !code.is_typing())
         {
            code.tell_cursor();
         }
      });

      let left = gtk::EventControllerFocus::new();
      let weak = Rc::downgrade(self);
      left.connect_leave(move |_| {
         if let Some(code) = weak.upgrade() {
            code.view.completion().hide();
            code.give();
         }
      });
      self.view.add_controller(left);

      if self.is_single {
         let keys = gtk::EventControllerKey::new();
         let weak = Rc::downgrade(self);
         keys.connect_key_pressed(move |_, key, _, _| {
            if !matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) {
               return glib::Propagation::Proceed;
            }

            weak.upgrade().into_iter().for_each(|code| code.give());
            glib::Propagation::Stop
         });
         self.view.add_controller(keys);
      }

      let weak = Rc::downgrade(self);
      self.view.connect_query_tooltip(move |view, x, y, _, tooltip| {
         let (x, y) = view.window_to_buffer_coords(gtk::TextWindowType::Widget, x, y);
         let tip = weak
            .upgrade()
            .zip(view.iter_at_location(x, y))
            .map(|(code, at)| code.tip_at(&at));
         tooltip.set_text(tip.as_deref());
         tip.is_some_and(|tip| !tip.is_empty())
      });

      let completion = self.view.completion();
      // Return takes the first word, as it does in the Python editor.
      completion.set_select_on_show(true);
      completion.add_provider(&WordProvider::new(&self.studio, &self.id));
   }

   /// The page gets the text once the user pauses.
   fn wait(self: &Rc<Self>) {
      let weak = Rc::downgrade(self);
      let timer = glib::timeout_add_local_once(TYPING_PAUSE, move || {
         if let Some(code) = weak.upgrade() {
            code.typed.take();
            code.give();
         }
      });

      if let Some(old) = self.typed.replace(Some(timer)) {
         old.remove();
      }
   }

   fn is_typing(&self) -> bool {
      self.typed.borrow().is_some()
   }

   /// Gives the text to the page now.
   pub fn give(&self) {
      if let Some(timer) = self.typed.take() {
         timer.remove();
      }

      let text = self.text();

      // Pasted lines become one.
      if self.is_single && text.contains('\n') {
         self.is_filling.set(true);
         self.put(&text, &text.replace('\n', " "));
         self.is_filling.set(false);
      }

      (self.give)(self.text());
      self.tell_cursor();
   }

   fn tell_cursor(&self) {
      let cursor = usize::try_from(self.buffer.cursor_position()).unwrap_or_default();
      self.studio.watch(|window| {
         if let Some(page) = window.page_mut() {
            page.cursor_moved(&self.id, cursor);
         }
      });
   }

   /// The text the editor holds.
   pub fn text(&self) -> String {
      let (start, end) = self.buffer.bounds();
      self.buffer.text(&start, &end, true).to_string()
   }

   /// What a line's problems say, else what the marks at a place say.
   fn tip_at(&self, at: &gtk::TextIter) -> String {
      let place = at.offset() as usize;
      let mut line_end = *at;
      line_end.forward_to_line_end();
      let line = (place - at.line_offset() as usize)..=line_end.offset() as usize;
      let marks = self.marks.borrow();
      let told = |is_wanted: &dyn Fn(&Mark) -> bool| {
         let mut tips: Vec<&str> = Vec::new();

         for mark in marks
            .iter()
            .filter(|mark| !mark.tip.is_empty() && is_wanted(mark))
         {
            if !tips.contains(&mark.tip.as_str()) {
               tips.push(&mark.tip);
            }
         }

         tips.join("\n")
      };
      let is_problem = |mark: &Mark| matches!(mark.style, MarkStyle::Problem | MarkStyle::Warning);
      let problems = told(&|mark| is_problem(mark) && line.contains(&mark.start));

      if problems.is_empty() {
         told(&|mark| (mark.start..mark.start + mark.length).contains(&place))
      } else {
         problems
      }
   }

   // -- showing ------------------------------------------------------------------------------------------------------

   /// Shows an element's text and marks, and brings its line into view if it asks for that. `keeps_text`: what the
   /// user is typing stays.
   pub fn show(&self, element: &Element, keeps_text: bool) {
      let text = self.text();

      if self.is_typing() || (keeps_text && text != element.value) {
         return;
      }

      self.is_filling.set(true);
      let is_new = text != element.value;

      if is_new {
         // Words suggested for the old text would stay over the window and take the next click.
         self.view.completion().hide();
         self.put(&text, &element.value);
      }

      if is_new || *self.marks.borrow() != element.marks {
         self.color(&element.marks, is_new);
      }

      self.is_filling.set(false);

      if element.reveal.request != self.revealed.replace(element.reveal.request) && element.reveal.line > 0 {
         let line = i32::try_from(element.reveal.line - 1).unwrap_or_default();

         if let Some(start) = self.buffer.iter_at_line(line) {
            let mut start = start;
            let length = start.chars_in_line();
            let column = i32::try_from(element.reveal.column.saturating_sub(1)).unwrap_or(length);
            start.forward_chars(column.min((length - 1).max(0)));
            self.buffer.place_cursor(&start);
            self.view.grab_focus();

            // The view knows its lines' places only once it has a size.
            let view = self.view.clone();
            let mark = self.buffer.create_mark(None, &start, true);
            glib::idle_add_local_once(move || {
               const MIDDLE: f64 = 0.4;
               view.scroll_to_mark(&mark, 0.0, true, 0.0, MIDDLE);
               view.buffer().delete_mark(&mark);
            });
         }
      }
   }

   /// Replaces what differs, so that the cursor, the selection and the view stay.
   fn put(&self, old: &str, new: &str) {
      let start = old.chars().zip(new.chars()).take_while(|(a, b)| a == b).count();
      let (old_count, new_count) = (old.chars().count(), new.chars().count());
      let left = old_count.min(new_count) - start;
      let end = old
         .chars()
         .rev()
         .zip(new.chars().rev())
         .take(left)
         .take_while(|(a, b)| a == b)
         .count();
      let mut from = self.buffer.iter_at_offset(start as i32);
      let mut to = self.buffer.iter_at_offset((old_count - end) as i32);
      self.buffer.delete(&mut from, &mut to);
      let added: String = new.chars().skip(start).take(new_count - end - start).collect();
      self.buffer.insert(&mut from, &added);
   }

   /// Colors the text by new marks; unless everything is new, only what lies between the first and the last difference.
   fn color(&self, marks: &[Mark], is_new: bool) {
      let old = self.marks.replace(marks.to_vec());
      let (same_start, same_end) = if is_new {
         (0, 0)
      } else {
         let start = old.iter().zip(marks).take_while(|(a, b)| a == b).count();
         let left = old.len().min(marks.len()) - start;
         (
            start,
            old.iter()
               .rev()
               .zip(marks.iter().rev())
               .take(left)
               .take_while(|(a, b)| a == b)
               .count(),
         )
      };
      let changed = &marks[same_start..marks.len() - same_end];
      let gone = &old[same_start..old.len() - same_end];

      if is_new {
         let (start, end) = self.buffer.bounds();
         self
            .tags
            .iter()
            .for_each(|(_, tag)| self.buffer.remove_tag(tag, &start, &end));
      } else {
         gone.iter().for_each(|mark| self.set_tag(mark, false));
      }

      changed.iter().for_each(|mark| self.set_tag(mark, true));
   }

   fn set_tag(&self, mark: &Mark, is_on: bool) {
      let Some((_, tag)) = self.tags.iter().find(|(style, _)| *style == mark.style) else {
         return;
      };
      let start = self.buffer.iter_at_offset(mark.start as i32);
      let end = self.buffer.iter_at_offset((mark.start + mark.length) as i32);

      if is_on {
         self.buffer.apply_tag(tag, &start, &end);
      } else {
         self.buffer.remove_tag(tag, &start, &end);
      }
   }
}
