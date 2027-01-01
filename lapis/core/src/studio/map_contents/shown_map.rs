//! The map a tab shows, which can be the one the Map tab shows.

use crate::studio::GameRef;
use crate::studio::form::{Element, Input};
use crate::studio::worlds::choice_of;
use crate::worlds::World;

/// Id of the check box.
pub const FOLLOW: &str = "follow";

/// The map a tab shows.
pub struct ShownMap {
   /// Its name.
   pub name: Option<String>,
   /// Whether the tab takes over what the Map tab shows.
   pub follows: bool,
}

impl Default for ShownMap {
   fn default() -> Self {
      Self {
         name: None,
         follows: true,
      }
   }
}

impl ShownMap {
   /// Takes over the Map tab's map. Tells whether it is another one.
   pub fn follow(&mut self, game: &GameRef) -> bool {
      let chosen = game
         .chosen_map()
         .filter(|name| self.follows && Some(name) != self.name.as_ref());
      let is_other = chosen.is_some();
      self.name = chosen.or(self.name.take());
      is_other
   }

   /// Shows the first map when the one shown is gone.
   pub fn refresh(&mut self, world: &World) {
      let names = world.map_names();
      let own = self.name.take().filter(|name| names.contains(name));
      self.name = own.or_else(|| names.into_iter().next());
   }

   /// Shows a map the user chose, which stays when the Map tab shows another.
   pub fn choose(&mut self, name: &str, game: &GameRef) {
      self.name = Some(name.to_string());
      self.follows = game.chosen_map().as_deref() == Some(name);
   }

   /// Takes the check box's input. Tells whether another map is shown now.
   pub fn follow_changed(&mut self, input: &Input, game: &GameRef) -> bool {
      self.follows = input.flag();
      self.follow(game)
   }

   /// The check box.
   pub fn follow_check(&self) -> Element {
      Element::check(FOLLOW, "Follow the Map tab", self.follows)
   }

   /// The chooser of the map.
   pub fn chooser(&self, id: &str, world: &World) -> Element {
      choice_of(
         id,
         "Map",
         self.name.as_deref().unwrap_or_default(),
         world.map_names(),
      )
   }
}
