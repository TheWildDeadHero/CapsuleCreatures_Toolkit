//! Several pages as the tabs of one.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::canvas::Canvas;
use super::form::{Element, Input, Kind, MenuItem};
use super::native::Part;
use super::page::{Answer, Ask, Completion, Page, SoundChange};
use crate::error::Outcome;

/// Ends a tab's name in front of the names of its elements; no page's name holds it.
const TAB_MARK: char = '\u{1D}';

/// A page made of other pages behind tabs. Each keeps its own elements' names: outside they stand behind the tab's.
/// Only the tab in front is built, so a page with many tabs stays quick.
pub struct Notebook {
   id: String,
   title: String,
   tabs: Vec<Box<dyn Page>>,
   current: usize,
   /// Changes made here: the choice of a tab, or other tabs.
   changes: u64,
}

impl Notebook {
   /// A page with tabs.
   pub fn new(id: impl Into<String>, title: impl Into<String>, tabs: Vec<Box<dyn Page>>) -> Self {
      Self {
         id: id.into(),
         title: title.into(),
         tabs,
         current: 0,
         changes: 0,
      }
   }

   /// Adds a tab at the end.
   pub fn push(&mut self, tab: Box<dyn Page>) {
      self.tabs.push(tab);
      self.changes += 1;
   }

   /// The pages behind the tabs.
   pub fn tabs(&self) -> &[Box<dyn Page>] {
      &self.tabs
   }

   /// The name of the tab in front.
   pub fn current(&self) -> Option<&str> {
      self.front().map(Page::id)
   }

   /// Brings the tab with a name to the front. Tells whether there is one.
   pub fn show(&mut self, id: &str) -> bool {
      let Some(at) = self.tabs.iter().position(|tab| tab.id() == id) else {
         return false;
      };

      if at != self.current {
         self.hidden();
         self.current = at;
         self.changes += 1;
         self.tabs[at].shown();
      }

      true
   }

   fn prefix(tab: &dyn Page) -> String {
      format!("{}{TAB_MARK}", tab.id())
   }

   fn front(&self) -> Option<&dyn Page> {
      self.tabs.get(self.current).map(Box::as_ref)
   }

   fn front_mut(&mut self) -> Option<&mut (dyn Page + 'static)> {
      self.tabs.get_mut(self.current).map(Box::as_mut)
   }

   /// The tab an element's name belongs to, and the name there.
   fn owner<'a>(&self, id: &'a str) -> Option<(usize, &'a str)> {
      let (tab, rest) = id.split_once(TAB_MARK)?;
      Some((self.tabs.iter().position(|page| page.id() == tab)?, rest))
   }
}

impl Page for Notebook {
   fn id(&self) -> &str {
      &self.id
   }

   fn title(&self) -> &str {
      &self.title
   }

   fn revision(&self) -> u64 {
      self.changes + self.tabs.iter().map(|tab| tab.revision()).sum::<u64>()
   }

   fn form(&self) -> Element {
      let tab_id = |tab: &dyn Page| format!("tab{TAB_MARK}{}", tab.id());
      let show = |(at, tab): (usize, &dyn Page)| {
         let inside = if at == self.current {
            vec![tab.form().prefixed(&Self::prefix(tab))]
         } else {
            vec![]
         };
         let mut shown = Element::group(Kind::Column, tab_id(tab), inside).growing();
         shown.label = tab.title().to_string();
         shown
      };
      let value = self.front().map(tab_id).unwrap_or_default();
      Element::group(
         Kind::Tabs,
         "tabs",
         self.tabs.iter().map(Box::as_ref).enumerate().map(show).collect(),
      )
      .with_value(value)
      .growing()
   }

   fn parts(&self) -> Vec<Part> {
      let part = |tab: &dyn Page| Part {
         id: tab.id().to_string(),
         title: tab.title().to_string(),
         ..Part::default()
      };
      self.tabs.iter().map(|tab| part(tab.as_ref())).collect()
   }

   fn front_part(&self) -> Option<String> {
      self.current().map(str::to_string)
   }

   fn front_form(&self) -> Element {
      match self.front() {
         Some(tab) => tab.form().prefixed(&Self::prefix(tab)),
         None => self.form(),
      }
   }

   fn show_part(&mut self, id: &str) -> bool {
      self.show(id)
   }

   fn hover_elements(&self) -> Vec<Element> {
      let Some(tab) = self.front() else {
         return Vec::new();
      };
      tab.hover_elements()
         .into_iter()
         .map(|element| element.prefixed(&Self::prefix(tab)))
         .collect()
   }

   fn input(&mut self, id: &str, input: Input) {
      if id == "tabs" {
         let wanted = input
            .text()
            .and_then(|value| value.split_once(TAB_MARK))
            .map(|(_, tab)| tab.to_string());
         wanted.iter().for_each(|tab| {
            self.show(tab);
         });
      } else if let Some((at, inner)) = self.owner(id) {
         let prefix = Self::prefix(self.tabs[at].as_ref());

         // The tabs inside name their pages with the prefix they were given.
         let own = match input {
            Input::Value(value) => {
               Input::Value(value.strip_prefix(&prefix).map(str::to_string).unwrap_or(value))
            }
            other => other,
         };
         self.tabs[at].input(inner, own);
      }
   }

   fn row_menu(&self, id: &str, row: Option<&str>) -> Vec<MenuItem> {
      self
         .owner(id)
         .map(|(at, inner)| self.tabs[at].row_menu(inner, row))
         .unwrap_or_default()
   }

   fn menu_chosen(&mut self, id: &str, row: Option<&str>, item: &str) {
      if let Some((at, inner)) = self.owner(id) {
         self.tabs[at].menu_chosen(inner, row, item);
      }
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      let (at, inner) = self.owner(id)?;
      self.tabs[at].canvas(inner)
   }

   fn take_ask(&mut self) -> Option<Ask> {
      self.tabs.iter_mut().find_map(|tab| {
         let mut ask = tab.take_ask()?;
         ask.id.insert_str(0, &Self::prefix(tab.as_ref()));
         Some(ask)
      })
   }

   fn ask_follows(&self, id: &str, filled: &Answer) -> Vec<Element> {
      self
         .owner(id)
         .map(|(at, inner)| self.tabs[at].ask_follows(inner, filled))
         .unwrap_or_default()
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if let Some((at, inner)) = self.owner(id) {
         self.tabs[at].answer(inner, answer);
      }
   }

   fn take_status(&mut self) -> Option<String> {
      self.tabs.iter_mut().filter_map(|tab| tab.take_status()).last()
   }

   fn shown(&mut self) {
      self.front_mut().into_iter().for_each(|tab| tab.shown());
   }

   fn hidden(&mut self) {
      self.front_mut().into_iter().for_each(|tab| tab.hidden());
   }

   fn menus(&self) -> Vec<MenuItem> {
      self.front().map(Page::menus).unwrap_or_default()
   }

   fn command(&mut self, id: &str) {
      self.front_mut().into_iter().for_each(|tab| tab.command(id));
   }

   fn complete(&self, id: &str, text: &str, cursor: usize) -> Completion {
      self
         .owner(id)
         .map(|(at, inner)| self.tabs[at].complete(inner, text, cursor))
         .unwrap_or_default()
   }

   fn cursor_moved(&mut self, id: &str, cursor: usize) {
      if let Some((at, inner)) = self.owner(id) {
         self.tabs[at].cursor_moved(inner, cursor);
      }
   }

   fn is_moving(&self) -> bool {
      self.tabs.iter().any(|tab| tab.is_moving())
   }

   fn tick(&mut self, now: u64) {
      self
         .tabs
         .iter_mut()
         .filter(|tab| tab.is_moving())
         .for_each(|tab| tab.tick(now));
   }

   fn take_sound(&mut self) -> Option<SoundChange> {
      self.tabs.iter_mut().find_map(|tab| tab.take_sound())
   }

   fn sound_failed(&mut self, problem: &str) {
      self.tabs.iter_mut().for_each(|tab| tab.sound_failed(problem));
   }

   fn take_copied(&mut self) -> Option<String> {
      self.tabs.iter_mut().find_map(|tab| tab.take_copied())
   }

   fn take_opened(&mut self) -> Option<PathBuf> {
      self.tabs.iter_mut().find_map(|tab| tab.take_opened())
   }

   fn file(&self) -> Option<PathBuf> {
      self.tabs.iter().find_map(|tab| tab.file())
   }

   fn unsaved_files(&self) -> Vec<PathBuf> {
      self.tabs.iter().flat_map(|tab| tab.unsaved_files()).collect()
   }

   fn is_dirty(&self) -> bool {
      self.tabs.iter().any(|tab| tab.is_dirty())
   }

   fn undo_label(&self) -> Option<String> {
      self.front()?.undo_label()
   }

   fn redo_label(&self) -> Option<String> {
      self.front()?.redo_label()
   }

   fn undo(&mut self) {
      self.front_mut().into_iter().for_each(|tab| tab.undo());
   }

   fn redo(&mut self) {
      self.front_mut().into_iter().for_each(|tab| tab.redo());
   }

   fn save(&mut self) -> Outcome<()> {
      self.tabs.iter_mut().try_for_each(|tab| tab.save())
   }
}

/// The values of an answer by id, for tests and pages that answer questions themselves.
pub fn accepted<const N: usize>(values: [(&str, &str); N]) -> Answer {
   Answer::Accept(BTreeMap::from(
      values.map(|(id, value)| (id.to_string(), value.to_string())),
   ))
}
