//! The core's questions as dialogs.

use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use studio_core::studio::{Answer, Ask, AskKind, Element, Kind, StudioWindow};

use crate::form_view::FormView;
use crate::studio::StudioRef;

const ACCEPT: &str = "accept";
const OTHER: &str = "other";
const CANCEL: &str = "cancel";

/// Width a question with fields asks for, pixels.
const FORM_WIDTH: i32 = 420;

/// Most height a question's elements take before they scroll, pixels.
const FORM_HEIGHT: i32 = 560;

/// Most letters of a text that is the dialog's own; a longer one scrolls.
const SHORT_TEXT: usize = 600;

/// Shows a question over a window and passes the answer on. Returns at once.
pub fn ask(studio: &StudioRef, question: Ask, parent: &adw::ApplicationWindow) {
   if question.kind == AskKind::Form {
      ask_form(studio, question, parent);
   } else {
      ask_path(studio, question, parent);
   }
}

fn ask_form(studio: &StudioRef, question: Ask, parent: &adw::ApplicationWindow) {
   let dialog = adw::AlertDialog::new(Some(&question.title), None);
   let form = Rc::new(FormView::new(studio, false));

   // A lone text is the dialog's own; anything else is a form under the title.
   match question.elements.as_slice() {
      [text] if text.kind == Kind::Text && text.label.len() <= SHORT_TEXT => dialog.set_body(&text.label),
      elements => {
         form.show(&Element::group(Kind::Column, "question", elements.to_vec()));
         let scroller = gtk::ScrolledWindow::builder()
            .child(&form.widget)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(FORM_HEIGHT)
            .min_content_width(FORM_WIDTH)
            .build();
         dialog.set_extra_child(Some(&scroller));
      }
   }

   // Some elements follow what is filled in.
   let (form_ref, asked, id) = (Rc::downgrade(&form), studio.clone(), question.id.clone());
   form.listen(move || {
      if let Some(form) = form_ref.upgrade() {
         let filled = Answer::Accept(form.values());
         let mut follows = asked.read(|window| window.ask_follows(&id, &filled));

         // What the user filled in stays.
         for element in &mut follows {
            if let Some(value) = filled.value(&element.id) {
               element.value = value.to_string();
            }
         }

         form.update(&follows);
      }
   });

   if question.accept.is_empty() {
      dialog.add_response(CANCEL, "_Close");
   } else {
      dialog.add_response(CANCEL, "_Cancel");

      if !question.other.is_empty() {
         dialog.add_response(OTHER, &question.other);
         dialog.set_response_appearance(OTHER, adw::ResponseAppearance::Destructive);
      }

      dialog.add_response(ACCEPT, &question.accept);
      dialog.set_response_appearance(ACCEPT, adw::ResponseAppearance::Suggested);
      dialog.set_default_response(Some(ACCEPT));
   }

   dialog.set_close_response(CANCEL);
   let (studio, answered) = (studio.clone(), form.clone());
   dialog.connect_response(None, move |_, response| {
      let answer = match response {
         ACCEPT => Answer::Accept(answered.values()),
         OTHER => Answer::Other,
         _ => Answer::Cancel,
      };
      studio.change(|window| window.answer(&question.id, &answer));
   });
   dialog.present(Some(parent));
   form.focus_line();
}

fn ask_path(studio: &StudioRef, question: Ask, parent: &adw::ApplicationWindow) {
   let dialog = gtk::FileDialog::builder().title(&question.title).build();

   if !question.patterns.is_empty() {
      let wanted = gtk::FileFilter::new();
      wanted.set_name(Some(&question.patterns.join(" ")));
      question
         .patterns
         .iter()
         .for_each(|pattern| wanted.add_pattern(pattern));
      let every = gtk::FileFilter::new();
      every.set_name(Some("All files"));
      every.add_pattern("*");
      dialog.set_filters(Some(&[wanted, every].into_iter().collect::<gio::ListStore>()));
   }

   // A question starts at a file or at a folder.
   if !question.start.is_empty() {
      let start = PathBuf::from(&question.start);
      let is_folder = start.is_dir();
      let file = gio::File::for_path(start);

      if is_folder {
         dialog.set_initial_folder(Some(&file));
      } else {
         dialog.set_initial_file(Some(&file));
      }
   }

   let studio = studio.clone();
   let id = question.id.clone();
   let give = move |paths: Vec<PathBuf>| {
      let answer = if paths.is_empty() {
         Answer::Cancel
      } else {
         StudioWindow::paths_answer(&paths)
      };
      studio.change(|window| window.answer(&id, &answer));
   };

   if question.kind == AskKind::OpenFile && question.many {
      dialog.open_multiple(Some(parent), gio::Cancellable::NONE, move |chosen| {
         let files = chosen.ok().into_iter().flat_map(|files| {
            files
               .iter::<gio::File>()
               .flatten()
               .filter_map(|file| file.path())
               .collect::<Vec<_>>()
         });
         give(files.collect());
      });
      return;
   }

   let answer = move |chosen: Result<gio::File, glib::Error>| {
      give(chosen.ok().and_then(|file| file.path()).into_iter().collect());
   };

   match question.kind {
      AskKind::SaveFile => dialog.save(Some(parent), gio::Cancellable::NONE, answer),
      AskKind::Folder => dialog.select_folder(Some(parent), gio::Cancellable::NONE, answer),
      _ => dialog.open(Some(parent), gio::Cancellable::NONE, answer),
   }
}
