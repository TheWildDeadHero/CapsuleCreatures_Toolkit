//! The box a move route is typed into, one step in each line. The steps are checked while they are typed and stored with
//! a button.

use crate::json::{Json, plain};
use crate::map_contents::objects::{self, RouteChange};
use crate::scripts::route_words::all_steps_help;
use crate::studio::form::{Element, Input, Kind};

/// The id of the button that stores the route.
pub(super) const APPLY: &str = "apply";

/// A route as it is typed.
#[derive(Default)]
pub(super) struct RouteBox {
   text: String,
   repeats: bool,
   skips: bool,
   /// What the box was filled from.
   source: Option<(String, Option<Json>)>,
}

impl RouteBox {
   /// Shows a stored route. What is typed stays while the route is the one it was typed over.
   pub(super) fn fill(&mut self, place: &str, route: Option<&Json>) {
      let source = (place.to_string(), route.cloned());

      if self.source.as_ref() == Some(&source) {
         return;
      }

      let route = route.filter(|route| route.as_object().is_some());
      let flag = |key: &str| route.and_then(|route| route.get(key)).and_then(Json::as_bool);
      let steps = route.map_or(&[][..], |route| route.entries("steps"));
      let steps: Vec<String> = steps
         .iter()
         .filter(|step| step.as_text().is_some())
         .map(plain)
         .collect();
      self.text = steps.join("\n");
      self.repeats = flag("repeat") != Some(false);
      self.skips = flag("skip") == Some(true);
      self.source = Some(source);
   }

   /// Takes what the user changed.
   pub(super) fn change(&mut self, id: &str, input: &Input) {
      match id {
         "steps" => self.text = input.text().unwrap_or_default().to_string(),
         "repeat" => self.repeats = input.flag(),
         "skip" => self.skips = input.flag(),
         _ => {}
      }
   }

   fn steps(&self) -> Vec<String> {
      objects::route_steps(&self.text.as_str().into()).unwrap_or_default()
   }

   /// The route to store.
   pub(super) fn route(&self) -> RouteChange {
      RouteChange {
         steps: self.steps(),
         repeats: Some(self.repeats),
         skips: Some(self.skips),
      }
   }

   /// The box. A route that cannot be edited is shown all the same.
   pub(super) fn element(&self, flags: Option<&[String]>, is_editable: bool) -> Element {
      let verdict = match objects::route_error(&self.steps(), self.repeats, self.skips, flags) {
         Ok(()) => Element::note("verdict", "The steps compile."),
         Err(problem) => Element::problem("verdict", format!("error: {}", problem.message())),
      };
      Element::group(
         Kind::Column,
         "route",
         vec![
            Element::new(Kind::Lines, "steps", "Move route")
               .with_value(&self.text)
               .with_hint("one step per line, e.g.\nleft 2\nwait 30\nright 2")
               .with_tip(all_steps_help())
               .when(is_editable),
            Element::group(
               Kind::Row,
               "route_row",
               vec![
                  Element::check("repeat", "repeat", self.repeats).when(is_editable),
                  Element::check("skip", "skip blocked", self.skips).when(is_editable),
                  Element::button(APPLY, "Apply route", "Store the steps (one undo step)").when(is_editable),
               ],
            ),
            verdict.when(is_editable),
         ],
      )
   }
}
