//! The moves a combination may teach a result of a species.

use crate::battle::{COMBINE_MOVES_KEY, Kind};
use crate::json::Json;
use crate::studio::battle::{Desk, choice_of, row};
use crate::studio::form::{Element, Input, Row};

const NOTE: &str = "Moves a combination may teach a result of this species (Structure > Combination: a method's \
                    combine_moves source).";

/// The moves, and the one to add.
#[derive(Default)]
pub struct CombineMoves {
   species: Option<String>,
   chosen: Option<usize>,
   added: String,
}

impl CombineMoves {
   fn moves(desk: &Desk, species: &str) -> Vec<String> {
      let Ok(entry) = desk.project.entry(Kind::Species, species) else {
         return Vec::new();
      };
      let given = entry.entries(COMBINE_MOVES_KEY).iter();
      given.filter_map(Json::as_text).map(str::to_string).collect()
   }

   /// Follows the species shown.
   pub fn refresh(&mut self, desk: &Desk, species: Option<&str>) {
      if self.species.as_deref() != species {
         self.species = species.map(str::to_string);
         self.chosen = None;
      }

      let count = species.map_or(0, |species| Self::moves(desk, species).len());
      self.chosen = self.chosen.filter(|at| *at < count);

      if !desk.project.has_entry(Kind::Moves, &self.added) {
         let first = desk.project.names(Kind::Moves).into_iter().next();
         self.added = first.unwrap_or_default();
      }
   }

   /// What the tab shows.
   pub fn form(&self, desk: &Desk, species: &str) -> Vec<Element> {
      let moves = Self::moves(desk, species);
      let rows = moves.iter().enumerate();
      let rows = rows.map(|(at, name)| Row::new(at.to_string(), [name])).collect();
      let chosen = self.chosen.map(|at| at.to_string()).unwrap_or_default();
      let button =
         |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(self.chosen.is_some());
      let buttons = vec![
         choice_of("combine.move", "", &self.added, desk.project.names(Kind::Moves)),
         Element::button("combine.add", "Add", "Add the move at the end"),
         button("combine.remove", "Remove", "Remove the selected move"),
         button("combine.up", "Up", ""),
         button("combine.down", "Down", ""),
      ];
      vec![
         Element::note("combine.note", NOTE),
         Element::rows("combine.moves", chosen, rows),
         row("combine.buttons", buttons),
      ]
   }

   /// Takes what the user did; `part` is an element's name after "combine.".
   pub fn input(&mut self, desk: &mut Desk, species: &str, part: &str, input: &Input) {
      let mut moves = Self::moves(desk, species);

      match (part, self.chosen) {
         ("moves", _) => {
            self.chosen = input.text().and_then(|key| key.parse().ok());
            return;
         }
         ("move", _) => {
            self.added = input.text().unwrap_or_default().to_string();
            return;
         }
         ("add", _) if !self.added.is_empty() && !moves.contains(&self.added) => {
            moves.push(self.added.clone())
         }
         ("remove", Some(at)) => {
            moves.remove(at);
         }
         ("up", Some(at)) if at > 0 => {
            moves.swap(at, at - 1);
            self.chosen = Some(at - 1);
         }
         ("down", Some(at)) if at + 1 < moves.len() => {
            moves.swap(at, at + 1);
            self.chosen = Some(at + 1);
         }
         _ => return,
      }

      let value = (!moves.is_empty()).then(|| Json::array(moves.iter().map(String::as_str)));
      desk.set_field(
         Kind::Species,
         species,
         COMBINE_MOVES_KEY,
         value,
         "Set combine moves",
      );
   }
}
