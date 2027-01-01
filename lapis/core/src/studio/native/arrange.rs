//! Takes a page's form apart: its tools, the panes at its sides and what is between them.

use super::fields::tidy;
use super::lists::attach;
use super::roles::role_of;
use crate::studio::form::{Element, Kind};

/// A width for a pane that has none, pixels.
const PANE_WIDTH: i32 = 280;

/// From this number of letters on, a remark at the top of a page is help that shows on demand.
const HELP_LETTERS: usize = 100;

/// Where a pane stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dock {
   /// Before the page: what chooses what the page shows.
   #[default]
   Start,
   /// After it: what tells about and changes what is chosen.
   End,
   /// Below it: what was found in it.
   Bottom,
}

/// A part at the side of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
   /// Its name, the same whatever it shows.
   pub id: String,
   /// What the user reads.
   pub title: String,
   /// The whole title where that is longer (empty: it is not).
   pub tip: String,
   /// Where it stands.
   pub dock: Dock,
   /// The width it starts with, pixels.
   pub width: i32,
   /// What it shows.
   pub form: Element,
}

/// A page as its desktop shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
   /// What explains the page (empty: nothing).
   pub help: String,
   /// The tool bar: groups of controls.
   pub tools: Vec<Element>,
   /// The panes at the sides, in order.
   pub panes: Vec<Pane>,
   /// The page itself.
   pub main: Element,
   /// Remarks below the page, such as whether it compiles.
   pub foot: Vec<Element>,
}

/// The titles of panes that do not name themselves, or that need a shorter name than they give themselves: by the end
/// of their ids, with "/" between the names of the tabs around them.
const TITLES: &[(&str, &str)] = &[
   ("map/maps_pane", "Maps"),
   ("map/settings", "Layers"),
   ("map/palette_pane", "Metatiles"),
   ("movement_modes/modes_pane", "Movement modes"),
   ("interactions/rule_form", "Rule"),
   ("regions/tree_pane", "Regions"),
   ("locations/styles_pane", "World and banners"),
   ("objects/object_forms", "Object"),
   ("vm_ext/files_pane", "Manifests"),
   ("vm_ext/details_pane", "Details"),
   ("animation/playback_pane", "Playback"),
   ("anim_script/scripts_pane", "Scripts"),
   ("anim_script/state_pane", "State"),
   ("anim_affine/file_pane", "File"),
   ("anim_scanline/settings_pane", "Settings"),
   ("anim_scanline/values_pane", "Values"),
   ("fonts/glyphs_pane", "Glyphs"),
   ("fonts/font_pane", "Font"),
   ("menu_styles/try_pane", "Try out"),
   ("screen_plans/plan_pane", "Plan"),
   ("ai/profile_list", "Profiles"),
   ("bench/form", "Scenario"),
   ("preview_pane", "Preview"),
   ("code_page/lists", "Missing characters"),
   ("sources/outline", "Outline"),
   ("sources/side", "Script settings"),
   ("sources/problems", PROBLEMS),
   ("data/side", "Manifest"),
   ("effects/owners_side", "Owners"),
   ("pipelines/steps_side", "Steps"),
   ("diagnostics", PROBLEMS),
];

/// The title of a list of what was found in a text.
const PROBLEMS: &str = "Problems";

/// What starts the part of a title that only explains it.
const EXPLANATION: &str = " (";

/// Ends of the ids of texts that are titles.
const TITLE_ENDS: [&str; 3] = ["title", "heading", "label"];

/// An id without the names of the tabs and panels around it.
fn own_id(element: &Element) -> &str {
   element.id.rsplit('\u{1D}').next().unwrap_or(&element.id)
}

/// The title an id is known by.
fn known_title(id: &str) -> Option<&'static str> {
   let path = id.replace(['\u{1D}', '\u{1F}'], "/");
   let named = |end: &str| {
      path
         .strip_suffix(end)
         .is_some_and(|before| before.is_empty() || before.ends_with('/'))
   };
   TITLES.iter().find(|(end, _)| named(end)).map(|(_, title)| *title)
}

/// Goes into containers that hold one container only, but for remarks below it, which are taken.
fn unwrapped(mut form: Element, foot: &mut Vec<Element>) -> Element {
   let is_container =
      |child: &Element| matches!(child.kind, Kind::Split | Kind::Column | Kind::Scroll | Kind::Tabs);

   while form.kind == Kind::Column
      && form.children.first().is_some_and(is_container)
      && form.children[1..].iter().all(is_remark)
   {
      let mut remarks = form.children.split_off(1);
      remarks.append(foot);
      *foot = remarks;
      form = form.children.remove(0);
   }

   form
}

/// Whether an element only tells something.
fn is_remark(element: &Element) -> bool {
   matches!(element.kind, Kind::Text | Kind::Note | Kind::Problem)
}

/// Whether a text is the title of what is below it.
fn is_title(element: &Element) -> bool {
   let is_named = || TITLE_ENDS.iter().any(|end| own_id(element).ends_with(end));
   element.kind == Kind::Heading || (element.kind == Kind::Text && is_named())
}

/// Takes the title out of a pane.
fn take_title(form: &mut Element) -> Option<String> {
   let known = known_title(&form.id).map(str::to_string);

   if form.children.first().is_some_and(is_title) {
      let title = form.children.remove(0);
      return Some(known.unwrap_or(title.label));
   }

   if known.is_none()
      && form
         .children
         .first()
         .is_some_and(|first| matches!(first.kind, Kind::Scroll | Kind::Column))
   {
      return take_title(&mut form.children[0]);
   }

   known
}

/// The panes of one at the side: one that is several areas below each other makes one of each.
fn panes_of(form: Element, dock: Dock) -> Vec<Pane> {
   let width = if form.width > 0 { form.width } else { PANE_WIDTH };
   let is_area = |child: &Element| matches!(child.kind, Kind::Scroll | Kind::Column) && child.fills_height();
   let parts = if form.kind == Kind::Column && form.children.len() > 1 && form.children.iter().all(is_area) {
      form.children
   } else {
      vec![form]
   };
   parts
      .into_iter()
      .map(|mut form| {
         form.width = 0;
         let named = take_title(&mut form).unwrap_or_default();
         let title = named.split(EXPLANATION).next().unwrap_or_default().to_string();
         Pane {
            id: form.id.clone(),
            tip: if title == named { String::new() } else { named },
            title,
            dock,
            width,
            form,
         }
      })
      .collect()
}

/// Takes the panes at the sides of what takes the room that is left.
fn take_panes(mut split: Element) -> (Element, Vec<Pane>) {
   let has_room = |child: &Element| child.width == 0;
   let first = split.children.iter().position(has_room).unwrap_or(0);
   let last = split.children.iter().rposition(has_room).unwrap_or(0);
   let after = split.children.split_off(last + 1);
   let middle = split.children.split_off(first);
   let mut panes: Vec<Pane> = split
      .children
      .drain(..)
      .flat_map(|pane| panes_of(pane, Dock::Start))
      .collect();
   panes.extend(after.into_iter().flat_map(|pane| panes_of(pane, Dock::End)));
   let mut middle = middle;

   // The first of several is the page; what stands beside it in the same room stays beside it.
   let main = if middle.len() == 1 {
      middle.remove(0)
   } else {
      split.children = middle;
      split
   };
   (main, panes)
}

/// Whether a row can stand on a tool bar.
fn is_tools(element: &Element) -> bool {
   let fits = |child: &Element| {
      matches!(
         child.kind,
         Kind::Toggle
            | Kind::Check
            | Kind::Choice
            | Kind::Button
            | Kind::Menu
            | Kind::Number
            | Kind::Text
            | Kind::Search
      )
   };
   element.kind == Kind::Row && !element.fills_height() && element.children.iter().all(fits)
}

/// Whether an element is what a page is about: a picture, a table or a text to work on.
fn is_work(element: &Element) -> bool {
   matches!(element.kind, Kind::Canvas | Kind::Rows | Kind::Code) && element.grows
}

/// Takes the rows above what a page is about.
fn take_tools(form: &mut Element) -> Vec<Element> {
   if form.kind != Kind::Column
      || !form
         .children
         .iter()
         .any(|child| is_work(child) || child.kind == Kind::Split)
   {
      return Vec::new();
   }

   let count = form.children.iter().take_while(|child| is_tools(child)).count();
   form.children.drain(..count).collect()
}

/// Takes a long remark at the top of a page.
fn take_help(form: &mut Element) -> String {
   let is_help = |first: &Element| {
      matches!(first.kind, Kind::Note | Kind::Text)
         && own_id(first).ends_with("note")
         && first.label.chars().count() >= HELP_LETTERS
   };

   if matches!(form.kind, Kind::Column | Kind::Scroll) && form.children.first().is_some_and(is_help) {
      form.children.remove(0).label
   } else {
      String::new()
   }
}

/// Takes the list of what was found in a text out of the page.
fn take_findings(main: &mut Element) -> Option<Pane> {
   let is_findings = |child: &Element| child.kind == Kind::Rows && known_title(&child.id) == Some(PROBLEMS);
   let at = main.children.iter().position(is_findings)?;
   let mut pane = panes_of(main.children.remove(at), Dock::Bottom).pop()?;
   pane.form.grows = true;
   Some(pane)
}

/// Marks what buttons and tools are for.
fn mark_roles(element: &mut Element) {
   if matches!(element.kind, Kind::Button | Kind::Toggle) {
      element.role = role_of(&element.id, &element.label);
   }

   element.children.iter_mut().for_each(mark_roles);
}

/// A page's form as its desktop shows it. What chooses what the page shows has the page's title where it has none.
pub fn arrange(mut form: Element, title: &str) -> Layout {
   attach(&mut form);
   let mut foot = Vec::new();
   form = unwrapped(form, &mut foot);
   let mut help = take_help(&mut form);
   form = unwrapped(form, &mut foot);
   let mut tools = Vec::new();
   let mut panes = Vec::new();

   if form.kind == Kind::Column
      && let Some(at) = form.children.iter().position(|child| child.kind == Kind::Split)
      && form.children[..at].iter().all(is_tools)
      && form.children[at + 1..].iter().all(is_remark)
   {
      let mut remarks = form.children.split_off(at + 1);
      remarks.append(&mut foot);
      foot = remarks;
      let split = form.children.remove(at);
      tools = form.children;
      form = split;
   }

   if form.kind == Kind::Split {
      (form, panes) = take_panes(form);
   }

   if help.is_empty() {
      help = take_help(&mut form);
   }

   tools.append(&mut take_tools(&mut form));
   panes.extend(take_findings(&mut form));
   form.width = 0;
   form.grows = true;

   for pane in &mut panes {
      if pane.title.is_empty() && pane.dock == Dock::Start {
         pane.title = title.to_string();
      }

      tidy(&mut pane.form);
      mark_roles(&mut pane.form);
   }

   tidy(&mut form);
   mark_roles(&mut form);
   tools.iter_mut().for_each(mark_roles);
   Layout {
      help,
      tools,
      panes,
      main: form,
      foot,
   }
}
