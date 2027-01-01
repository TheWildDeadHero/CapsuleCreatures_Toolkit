//! The core's words for the cursor of a source text, as suggestions of GtkSourceView.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gio, glib};
use sourceview::subclass::prelude::*;
use studio_core::studio::Completion;

use crate::studio::StudioRef;

/// What a provider gives: a list of words, now.
type Found = Pin<Box<dyn Future<Output = Result<gio::ListModel, glib::Error>>>>;

mod imp {
   use super::*;

   /// One suggested word.
   #[derive(Default)]
   pub struct Word {
      pub(super) text: RefCell<String>,
      pub(super) meaning: RefCell<String>,
   }

   #[glib::object_subclass]
   impl ObjectSubclass for Word {
      const NAME: &'static str = "CarnelianWord";
      type Type = super::Word;
      type Interfaces = (sourceview::CompletionProposal,);
   }

   impl ObjectImpl for Word {}

   impl CompletionProposalImpl for Word {}

   /// Asks the page for words.
   #[derive(Default)]
   pub struct WordProvider {
      pub(super) studio: RefCell<Option<StudioRef>>,
      pub(super) id: RefCell<String>,
   }

   #[glib::object_subclass]
   impl ObjectSubclass for WordProvider {
      const NAME: &'static str = "CarnelianWordProvider";
      type Type = super::WordProvider;
      type Interfaces = (sourceview::CompletionProvider,);
   }

   impl ObjectImpl for WordProvider {}

   impl WordProvider {
      /// The words that can stand at the cursor.
      fn ask(&self, buffer: &gtk::TextBuffer) -> Completion {
         let (start, end) = buffer.bounds();
         let text = buffer.text(&start, &end, true);
         let cursor = usize::try_from(buffer.cursor_position()).unwrap_or_default();
         let studio = self.studio.borrow();
         let found = studio.as_ref().and_then(|studio| {
            studio.read(|window| {
               window
                  .page()
                  .map(|page| page.complete(&self.id.borrow(), &text, cursor))
            })
         });
         found.unwrap_or_default()
      }

      fn words(&self, context: &sourceview::CompletionContext) -> gio::ListModel {
         let mut words = gio::ListStore::new::<super::Word>();

         if let Some(buffer) = context.buffer() {
            let found = self.ask(buffer.upcast_ref());
            words.extend(
               found
                  .words
                  .iter()
                  .map(|(text, meaning)| super::Word::new(text, meaning)),
            );
         }

         words.upcast()
      }
   }

   impl CompletionProviderImpl for WordProvider {
      fn populate_future(&self, context: &sourceview::CompletionContext) -> Found {
         let words = self.words(context);
         Box::pin(async move { Ok(words) })
      }

      fn refilter(&self, context: &sourceview::CompletionContext, _model: &gio::ListModel) {
         // The page knows best what fits after another letter.
         let provider = self.obj().clone();
         context.set_proposals_for_provider(&provider, Some(&self.words(context)));
      }

      fn display(
         &self,
         _context: &sourceview::CompletionContext,
         proposal: &sourceview::CompletionProposal,
         cell: &sourceview::CompletionCell,
      ) {
         let Some(word) = proposal.downcast_ref::<super::Word>() else {
            return;
         };

         match cell.column() {
            sourceview::CompletionColumn::TypedText => cell.set_text(Some(&word.imp().text.borrow())),
            sourceview::CompletionColumn::After => cell.set_text(Some(&word.imp().meaning.borrow())),
            _ => cell.set_text(None),
         }
      }

      fn activate(&self, context: &sourceview::CompletionContext, proposal: &sourceview::CompletionProposal) {
         let (Some(buffer), Some(word)) = (context.buffer(), proposal.downcast_ref::<super::Word>()) else {
            return;
         };
         let replaced = i32::try_from(self.ask(buffer.upcast_ref()).replaced).unwrap_or_default();
         let mut end = buffer.iter_at_mark(&buffer.get_insert());
         let mut start = end;
         start.backward_chars(replaced);
         buffer.begin_user_action();
         buffer.delete(&mut start, &mut end);
         buffer.insert(&mut start, &word.imp().text.borrow());
         buffer.end_user_action();
      }
   }
}

glib::wrapper! {
   /// One suggested word.
   pub struct Word(ObjectSubclass<imp::Word>) @implements sourceview::CompletionProposal;
}

glib::wrapper! {
   /// Suggests the words the page names.
   pub struct WordProvider(ObjectSubclass<imp::WordProvider>) @implements sourceview::CompletionProvider;
}

impl Word {
   fn new(text: &str, meaning: &str) -> Self {
      let word: Self = glib::Object::new();
      word.imp().text.replace(text.to_string());
      word.imp().meaning.replace(meaning.to_string());
      word
   }
}

impl WordProvider {
   /// Suggestions for an element of the page in front.
   pub fn new(studio: &StudioRef, id: &str) -> Self {
      let provider: Self = glib::Object::new();
      provider.imp().studio.replace(Some(studio.clone()));
      provider.imp().id.replace(id.to_string());
      provider
   }
}
