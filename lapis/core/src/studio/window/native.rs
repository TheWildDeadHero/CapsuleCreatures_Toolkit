//! What the desktop's own view needs of the window: the places to go to, the way back, and the page taken apart.

use super::StudioWindow;
use crate::studio::form::MenuItem;
use crate::studio::native::places::{place_id, place_of};
use crate::studio::native::{Layout, Place, View, arrange};

/// The setting of the part of a page that was in front last (one per game and page).
const PART_SETTING: &str = "part:";

/// The commands that go back and forward.
const BACK: &str = "go.back";
const FORWARD: &str = "go.forward";

/// Most places to go back to.
const MOST_PLACES: usize = 50;

/// Where the user was.
#[derive(Debug, Default)]
pub(super) struct Trail {
   places: Vec<String>,
   /// The place in front among them.
   at: usize,
}

impl Trail {
   /// Notes the place in front. Going on from an earlier place forgets those after it.
   fn note(&mut self, place: &str) {
      if self.places.get(self.at).is_some_and(|known| known == place) {
         return;
      }

      self.places.truncate(self.at + 1);
      self.places.push(place.to_string());
      let too_many = self.places.len().saturating_sub(MOST_PLACES);
      self.places.drain(..too_many);
      self.at = self.places.len() - 1;
   }
}

impl StudioWindow {
   /// Sets the view the window is shown in. In the desktop's own one it also remembers the part of each page that was
   /// in front, and the way back.
   pub fn set_view(&mut self, view: View) {
      if self.view != Some(view) {
         self.view = Some(view);
         self.trail = Trail::default();
         self.changes += 1;
         self.note_place();
      }
   }

   /// Shows the window in the view the user chose in an application, and gives it; nothing before the first choice:
   /// then the application asks for it before it shows anything else.
   pub fn use_chosen_view(&mut self, application: &str) -> Option<View> {
      let chosen = View::chosen(&self.settings, application);
      chosen.into_iter().for_each(|view| self.set_view(view));
      chosen
   }

   /// Remembers the view the user chose in an application, and shows the window in it.
   pub fn choose_view(&mut self, application: &str, view: View) {
      view.choose(&self.settings, application);
      self.set_view(view);
   }

   /// The pages and their parts, in the order of the navigation list.
   pub fn places(&self) -> Vec<Place> {
      let mut places = Vec::new();

      for (index, page) in self.pages.iter().enumerate() {
         let parts = page.parts();
         let tip = self.page_label(index).map(|label| label.tip).unwrap_or_default();
         places.push(Place {
            id: place_id(page.id(), None),
            page: page.id().to_string(),
            title: page.title().to_string(),
            tip,
            is_dirty: page.is_dirty(),
            ..Place::default()
         });
         places.extend(parts.into_iter().map(|part| Place {
            id: place_id(page.id(), Some(&part.id)),
            page: page.id().to_string(),
            title: part.title,
            group: part.group,
            tip: part.tip,
            is_part: true,
            is_dirty: false,
         }));
      }

      places
   }

   /// The id of the place in front.
   pub fn place(&self) -> String {
      let page = self.pages.get(self.current);
      page
         .map(|page| place_id(page.id(), page.front_part().as_deref()))
         .unwrap_or_default()
   }

   /// Brings a place to the front.
   pub fn go_to(&mut self, place: &str) {
      let (page, part) = place_of(place);

      if self.show_named(page)
         && let Some(part) = part
      {
         self.pages[self.current].show_part(part);
      }

      self.changes += 1;
      self.note_place();
   }

   /// The page in front, taken apart for the desktop's own view.
   pub fn layout(&self) -> Option<Layout> {
      let started = self.recorder.starting();
      let layout = self.page().map(|page| {
         let front = page.front_part();
         let parts = page.parts();
         let part = parts.iter().find(|part| Some(&part.id) == front.as_ref());
         let title = part.map_or(page.title(), |part| part.title.as_str());
         arrange(page.front_form(), title)
      });
      self.noted("layout", started);
      layout
   }

   /// Notes where the user is. Call it after everything that may have brought another place to the front.
   pub(super) fn note_place(&mut self) {
      if self.view != Some(View::Native) || self.pages.is_empty() {
         return;
      }

      let place = self.place();
      self.trail.note(&place);

      if let (Some(game), (page, Some(part))) = (&self.game, place_of(&place)) {
         let setting = game.own_setting(&format!("{PART_SETTING}{page}"));
         self.settings.set_text(&setting, part);
      }
   }

   /// Brings the part of each page that was in front last to the front, for a game that was just opened.
   pub(super) fn restore_parts(&mut self) {
      self.trail = Trail::default();

      if self.view != Some(View::Native) {
         return;
      }

      let Some(game) = &self.game else {
         return;
      };

      for page in &mut self.pages {
         let setting = game.own_setting(&format!("{PART_SETTING}{}", page.id()));

         if let Some(part) = self.settings.text(&setting) {
            page.show_part(&part);
         }
      }
   }

   /// The entries of the Go menu that follow where the user was.
   pub(super) fn trail_entries(&self) -> Vec<MenuItem> {
      if self.view != Some(View::Native) {
         return Vec::new();
      }

      vec![
         MenuItem::command(BACK, "Back", "Alt+Left", self.trail.at > 0),
         MenuItem::command(
            FORWARD,
            "Forward",
            "Alt+Right",
            self.trail.at + 1 < self.trail.places.len(),
         ),
         MenuItem::line(),
      ]
   }

   /// Goes back or forward. Tells whether it was such a command.
   pub(super) fn follow_trail(&mut self, command: &str) -> bool {
      let at = match command {
         BACK => self.trail.at.checked_sub(1),
         FORWARD => Some(self.trail.at + 1),
         _ => return false,
      };

      if let Some((at, place)) = at.and_then(|at| Some((at, self.trail.places.get(at)?.clone()))) {
         self.trail.at = at;
         self.go_to(&place);
      }

      true
   }
}
