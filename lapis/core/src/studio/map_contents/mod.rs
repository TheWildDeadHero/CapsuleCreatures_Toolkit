//! The World page's tabs for what is put on maps, and what these areas add to the map editor.

mod encounter_tools;
mod encounters_panel;
mod event_tools;
mod events_panel;
mod locations_panel;
mod object_tools;
mod objects_panel;
mod override_tools;
mod overrides_panel;
mod picture_view;
mod shown_map;

use std::rc::Rc;

use super::game::GameRef;
use super::maps::MapExtensions;
use super::page::Page;
use super::worlds::Tab;
use crate::studio::form::Element;
use crate::worlds::{Diagnostic, Severity, World};

/// Findings listed in a tab at most.
const SHOWN_PROBLEMS: usize = 8;

/// The tabs for a world, in order.
pub fn tabs(game: &GameRef, world: &Rc<World>) -> Vec<Box<dyn Page>> {
   let share = || Rc::clone(world);
   vec![
      Box::new(Tab(encounters_panel::EncountersPanel::new(game, share()))),
      Box::new(Tab(events_panel::EventsPanel::new(game, share()))),
      Box::new(Tab(locations_panel::LocationsPanel::new(game, share()))),
      Box::new(Tab(objects_panel::ObjectsPanel::new(game, share()))),
      Box::new(Tab(overrides_panel::OverridesPanel::new(game, share()))),
   ]
}

/// The tools, overlays and hover texts for the map editor.
pub fn map_extensions(game: &GameRef) -> MapExtensions {
   MapExtensions {
      tools: vec![
         Rc::new(encounter_tools::EncounterBrush::default()),
         Rc::new(event_tools::EventTool::new(game)),
         Rc::new(object_tools::ObjectTool::new(game)),
         Rc::new(override_tools::OverrideTool::new(game)),
      ],
      overlays: vec![
         Rc::new(encounter_tools::EncounterOverlay),
         Rc::new(event_tools::EventOverlay),
         Rc::new(object_tools::ObjectOverlay),
         Rc::new(override_tools::OverrideOverlay::new(game)),
      ],
      hover_texts: vec![
         Box::new(encounter_tools::hover_text),
         Box::new(event_tools::hover_text),
         Box::new(locations_panel::hover_text),
         Box::new(object_tools::hover_text),
         Box::new(override_tools::hover_text),
      ],
   }
}

/// Findings as lines, the first ones.
fn problems_text(problems: &[Diagnostic]) -> Element {
   let line = |problem: &Diagnostic| {
      let level = match problem.severity {
         Severity::Error => "Error",
         Severity::Warning => "Warning",
         Severity::Info => "Info",
      };
      let at = problem
         .at
         .map_or(String::new(), |at| format!(" ({}, {})", at.x, at.y));
      format!("{level}: {}{at}", problem.message)
   };
   let lines: Vec<String> = problems.iter().take(SHOWN_PROBLEMS).map(line).collect();

   match problems.iter().any(|problem| problem.severity == Severity::Error) {
      true => Element::problem("problems", lines.join("\n")),
      false if lines.is_empty() => Element::note("problems", "No problems."),
      false => Element::note("problems", lines.join("\n")),
   }
}
