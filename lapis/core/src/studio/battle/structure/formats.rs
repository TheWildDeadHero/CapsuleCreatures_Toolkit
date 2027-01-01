//! The panel of the battle formats: the sides, who reaches whom, and where everyone stands.

use std::rc::Rc;

use crate::battle::Kind as ListKind;
use crate::battle::presenters::{blend_max, screen_size};
use crate::battle::structure::formats::{FAINTED_KEY, FormatRow, PARTY_MAX_KEY, RANGE_KEY, Spot, Standing};
use crate::compilers::battle::turn::{FORMAT_RANGES, MAX_POSITIONS, MAX_SIDES, MIN_SIDES, ON_TARGET_FAINTED};
use crate::json::Json;
use crate::studio::battle::presenter_view::{Frame, PresenterView, Stage};
use crate::studio::battle::{BattleSession, Desk, EntryList, Manifest, Panel, choice_of, column, row};
use crate::studio::canvas::Canvas;
use crate::studio::form::{CellForm, Element, Input, Kind, Row, Tone};
use crate::studio::page::Answer;

/// The button of the list that deletes the chosen format.
const DELETE: &str = "entry.delete";

const SIDES: &str = "sides";
const PLACES: &str = "places";
const STANDS: &str = "stands";
const PREVIEW: &str = "preview";

/// What the number of a side's positions begins with.
const SIDE: &str = "side";

/// Where x stands in the tables of the places and of the stands.
const PLACE_X: usize = 2;
const STAND_X: usize = 1;

/// The panel.
pub struct FormatsPanel {
   desk: Desk,
   entries: EntryList,
   format: Option<FormatRow>,
   view: PresenterView,
}

impl FormatsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
         entries: EntryList::new(ListKind::Formats),
         format: None,
         view: PresenterView::default(),
      }
   }

   fn side_fields(&self, format: &FormatRow) -> Element {
      let count = format.sides.len() as i64;
      let mut elements = vec![
         Element::number(SIDES, "Sides", count, MIN_SIDES as i64, MAX_SIDES as i64),
         Element::text("sides.title", "positions per side:"),
      ];
      elements.extend(format.sides.iter().enumerate().map(|(side, positions)| {
         let id = format!("{SIDE}.{side}");
         Element::number(id, "", positions.len() as i64, 1, MAX_POSITIONS as i64)
      }));
      row("sides.row", elements)
   }

   fn places(&self, format: &FormatRow) -> Element {
      let columns = [
         ("Position", CellForm::Text),
         ("Side", CellForm::Text),
         ("X", CellForm::Edit),
         ("Y", CellForm::Edit),
      ];
      let shown = |(position, (x, y)): (usize, &Spot)| {
         let side = format.side_of(position);
         let side = side.map_or("?".to_string(), |side| side.to_string());
         Row::new(
            position.to_string(),
            [position.to_string(), side, x.to_string(), y.to_string()],
         )
      };
      let rows = format.places.iter().enumerate().map(shown).collect();
      column(
         "places.part",
         vec![
            Element::text("places.title", "Screen places"),
            Element::table(PLACES, "", columns, rows).growing(),
         ],
      )
      .growing()
   }

   fn stands(&self, format: &FormatRow) -> Element {
      let columns = [
         ("Side", CellForm::Text),
         ("X", CellForm::Edit),
         ("Y", CellForm::Edit),
      ];
      let shown = |(side, (x, y)): (usize, &Spot)| {
         let line = Row::new(side.to_string(), [side.to_string(), x.to_string(), y.to_string()]);

         if format.has_own_stands {
            line
         } else {
            line
               .toned(Tone::Faint)
               .with_tip("engine default (the manifest leaves it out)")
         }
      };
      let rows = format.stands.iter().enumerate().map(shown).collect();
      column(
         "stands.part",
         vec![
            Element::text("stands.title", "Presenter stands"),
            Element::table(STANDS, "", columns, rows).growing(),
            Element::button(
               "clear_stands",
               "At first positions",
               "Drop the format's own stands: each side stands at its first position",
            ),
         ],
      )
      .growing()
   }

   fn details(&self) -> Vec<Element> {
      let note = format!(
         "A format puts {MIN_SIDES}-{MAX_SIDES} sides on the field, at most {MAX_POSITIONS} positions in all, \
          numbered side by side. Each position has a screen place; each side's presenters stand at its stand (default: \
          its first position)."
      );
      let mut elements = vec![Element::note("note", note)];

      if let Some(format) = &self.format {
         let party_max = format.party_max.as_ref().and_then(Json::as_integer);
         let most = format!("Most per {}", self.desk.word("party"));
         let tables = Element::group(
            Kind::Split,
            "tables",
            vec![self.places(format), self.stands(format)],
         );
         elements.extend([
            self.side_fields(format),
            choice_of(RANGE_KEY, "Range", &format.range, FORMAT_RANGES),
            choice_of(
               FAINTED_KEY,
               "Target fainted",
               &format.on_target_fainted,
               ON_TARGET_FAINTED,
            ),
            Element::number(
               PARTY_MAX_KEY,
               most,
               party_max.unwrap_or_default(),
               0,
               self.desk.project.party_size(),
            )
            .lowest_as("party size"),
            tables.growing(),
            Element::new(Kind::Canvas, PREVIEW, ""),
         ]);
      }

      elements.push(self.desk.errors());
      elements
   }

   fn show(&mut self) {
      let stage = Stage {
         screen: screen_size(),
         most_weight: blend_max(),
         ..Stage::default()
      };
      let Some(format) = &self.format else {
         return self.view.show(stage, Vec::new());
      };
      let caption = match &format.problem {
         Some(problem) => problem.clone(),
         None => format!("{}: {} positions", format.name, format.positions()),
      };
      let stage = Stage {
         battlers: format.places.clone(),
         stands: format.stands.clone(),
         ..stage
      };
      // A frame without a sprite: only what it says shows.
      let words = Frame {
         caption,
         ..Frame::default()
      };
      self.view.show(stage, vec![words]);
   }

   fn set_field(&mut self, name: &str, key: &str, value: Json) {
      self.desk.edit(&format!("Format {key}"), |project| {
         project.set_format_field(name, key, value)
      });
   }

   fn set_sides(&mut self, format: &FormatRow, side: Option<usize>, count: i64) {
      let mut counts: Vec<i64> = format.sides.iter().map(|side| side.len() as i64).collect();

      match side {
         Some(side) => {
            if let Some(own) = counts.get_mut(side) {
               *own = count;
            }
         }
         None => counts.resize(usize::try_from(count).unwrap_or_default(), 1),
      }

      self.desk.edit("Format sides", |project| {
         project.set_format_sides(&format.name, &counts)
      });
   }

   fn set_place(&mut self, format: &FormatRow, what: Standing, index: &str, column: usize, text: &str) {
      let (spots, x_column) = match what {
         Standing::Position => (&format.places, PLACE_X),
         Standing::Presenters => (&format.stands, STAND_X),
      };
      let found = index.parse::<usize>().ok();
      let Some((index, spot)) = found.and_then(|index| Some((index, *spots.get(index)?))) else {
         return;
      };
      let Ok(number) = text.trim().parse::<i64>() else {
         self.desk.say("Screen coordinates are whole numbers.");
         return self.desk.touch();
      };
      let spot = if column == x_column {
         (number, spot.1)
      } else {
         (spot.0, number)
      };
      self.desk.edit("Format place", |project| {
         project.set_format_place(&format.name, what, index as i64, spot)
      });
   }
}

impl Panel for FormatsPanel {
   fn id(&self) -> &'static str {
      "formats"
   }

   fn title(&self) -> String {
      "Formats".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.entries.refresh(&self.desk.project);
      let mut formats = self.desk.project.formats().into_iter();
      self.format = formats.find(|format| Some(format.name.as_str()) == self.entries.chosen());
      self.show();
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "formats",
         vec![
            self.entries.form(&self.desk),
            column("details", self.details()).growing(),
         ],
      )
      .growing()
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      if id == PREVIEW { Some(&mut self.view) } else { None }
   }

   fn input(&mut self, id: &str, input: Input) {
      let format = self.format.clone();

      if let (DELETE, Some(format)) = (id, &format) {
         // Unlike another entry, the last format cannot go.
         self
            .desk
            .edit("Delete format", |project| project.remove_format(&format.name));
         return;
      }

      if self.entries.input(&mut self.desk, id, &input) {
         return;
      }

      let Some(format) = format else {
         return;
      };

      match (id, &input) {
         (RANGE_KEY | FAINTED_KEY, Input::Value(word)) => {
            self.set_field(&format.name, id, word.as_str().into())
         }
         (PARTY_MAX_KEY, _) => {
            if let Some(most) = input.number() {
               let most = if most > 0 { most.into() } else { Json::Null };
               self.set_field(&format.name, id, most);
            }
         }
         (PLACES, Input::EditCell(index, column, text)) => {
            self.set_place(&format, Standing::Position, index, *column, text);
         }
         (STANDS, Input::EditCell(index, column, text)) => {
            self.set_place(&format, Standing::Presenters, index, *column, text);
         }
         ("clear_stands", _) => {
            self.desk.edit("Format stands", |project| {
               project.clear_format_stands(&format.name)
            });
         }
         _ => {
            let side = id
               .strip_prefix(SIDE)
               .and_then(|side| side.strip_prefix('.')?.parse().ok());

            if let Some(count) = input.number().filter(|_| id == SIDES || side.is_some()) {
               self.set_sides(&format, side, count);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.entries.answer(&mut self.desk, id, answer);
   }

   fn choose(&mut self, what: &str) -> bool {
      self.entries.choose(&self.desk.project, what)
   }
}
