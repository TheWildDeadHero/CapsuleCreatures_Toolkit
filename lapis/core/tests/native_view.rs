//! The desktop's own view: it takes every page apart without losing a control, leads everywhere, and finds its way
//! back.

mod common;

use std::collections::BTreeMap;

use common::{Place, engine_apps, has_engine};
use studio_core::studio::{Dock, Element, Input, Kind, Layout, Role, Settings, StudioWindow, View};

const GAME: &str = "apps/sandbox_map/reference/project.json";

/// The name the tests' application keeps its choice under.
const APPLICATION: &str = "test";

fn open(place: &Place, settings: Settings) -> StudioWindow {
   let mut window = StudioWindow::with_settings(settings);
   window.set_view(View::Native);
   window.open(&place.file(GAME));
   window.follow_wishes();
   window
}

/// How often each control is there. What only holds or names others may go; the actions of a list count as buttons.
fn count_controls(element: &Element, found: &mut BTreeMap<String, usize>) {
   let is_frame = matches!(
      element.kind,
      Kind::Split
         | Kind::Column
         | Kind::Row
         | Kind::Field
         | Kind::Group
         | Kind::Heading
         | Kind::Text
         | Kind::Note
   );

   if !is_frame {
      *found.entry(element.id.clone()).or_default() += 1;
   }

   if element.kind == Kind::Rows {
      for action in &element.items {
         *found.entry(action.id.clone()).or_default() += 1;
      }
   }

   element
      .children
      .iter()
      .for_each(|child| count_controls(child, found));
}

fn parts(layout: &Layout) -> Vec<&Element> {
   let panes = layout.panes.iter().map(|pane| &pane.form);
   layout
      .tools
      .iter()
      .chain(panes)
      .chain([&layout.main])
      .chain(&layout.foot)
      .collect()
}

fn find<'a>(layout: &'a Layout, end: &str) -> Option<&'a Element> {
   fn inside<'a>(element: &'a Element, end: &str) -> Option<&'a Element> {
      let own = element.id.ends_with(end).then_some(element);
      own.or_else(|| element.children.iter().find_map(|child| inside(child, end)))
   }

   parts(layout).into_iter().find_map(|part| inside(part, end))
}

/// Goes to the place with a title.
fn go(window: &mut StudioWindow, page: &str, title: &str) {
   let places = window.places();
   let place = places
      .iter()
      .find(|place| place.page == page && place.title == title)
      .unwrap_or_else(|| panic!("no place {page} / {title}"));
   window.go_to(&place.id);
   window.follow_wishes();
}

#[test]
fn every_page_keeps_its_controls() {
   if !has_engine() {
      return;
   }

   let place = engine_apps(&["sandbox_map"]);
   let mut window = open(&place, Settings::default());
   let places = window.places();
   assert!(
      places.iter().filter(|place| place.is_part).count() > 60,
      "the tabs and panels"
   );

   for target in &places {
      window.go_to(&target.id);
      window.follow_wishes();

      if target.is_part {
         assert_eq!(window.place(), target.id);
      }

      let layout = window.layout().expect("a page");
      let (mut before, mut after) = (BTreeMap::new(), BTreeMap::new());
      let front = window.page().expect("a page").front_form();
      count_controls(&front, &mut before);
      parts(&layout)
         .into_iter()
         .for_each(|part| count_controls(part, &mut after));
      assert_eq!(before, after, "{}", target.title);

      for pane in &layout.panes {
         assert!(
            !pane.title.is_empty(),
            "{}: {} has no title",
            target.title,
            pane.id
         );
      }
   }
}

#[test]
fn the_map_page_has_tools_and_panes() {
   if !has_engine() {
      return;
   }

   let place = engine_apps(&["sandbox_map"]);
   let mut window = open(&place, Settings::default());
   go(&mut window, "world", "Map");
   let layout = window.layout().expect("the page");
   let titles: Vec<_> = layout
      .panes
      .iter()
      .map(|pane| (pane.dock, pane.title.as_str()))
      .collect();
   assert_eq!(
      titles,
      [
         (Dock::Start, "Maps"),
         (Dock::End, "Layers"),
         (Dock::End, "Metatiles")
      ]
   );
   assert_eq!(layout.tools.len(), 2);
   assert_eq!(layout.tools[0].children[0].role, Role::Paint);

   // The list of maps has its buttons as actions, and pressing one is what the button did.
   let maps = find(&layout, "\u{1D}maps").expect("the maps");
   let roles: Vec<_> = maps.items.iter().map(|item| item.role).collect();
   assert_eq!(roles, [Role::Add, Role::Add]);
   let new_map = maps.items[0].id.clone();
   window.input(&new_map, Input::Press);
   assert!(window.take_ask().is_some(), "the question for the new map");
}

#[test]
fn fields_stand_below_each_other() {
   if !has_engine() {
      return;
   }

   let place = engine_apps(&["sandbox_map"]);
   let mut window = open(&place, Settings::default());
   go(&mut window, "battle", "Species");
   let layout = window.layout().expect("the page");
   let species = find(&layout, "entries").expect("the species");
   let roles: Vec<_> = species.items.iter().map(|item| item.role).collect();
   assert_eq!(
      roles,
      [
         Role::Add,
         Role::Duplicate,
         Role::Rename,
         Role::Remove,
         Role::Up,
         Role::Down
      ]
   );
   let stats = find(&layout, "bases.title").expect("the stats");
   assert_eq!((stats.kind, stats.label.as_str()), (Kind::Group, "Base Stats"));
   assert!(stats.children.iter().all(|child| child.kind == Kind::Number));
   let types = find(&layout, "types.title").expect("the types");
   assert_eq!((types.kind, types.children.len()), (Kind::Field, 2));

   // The buttons beside what can be taught are not the list's above it.
   let learned = find(&layout, "learnset").expect("the learnset");
   assert_eq!(learned.items.len(), 1);
   assert!(find(&layout, "teach.remove").is_some());
}

#[test]
fn the_way_back_is_known() {
   if !has_engine() {
      return;
   }

   let place = engine_apps(&["sandbox_map"]);
   let settings = place.file("config/settings.json");
   let mut window = open(&place, Settings::from_file(settings.clone()));
   go(&mut window, "world", "Events");
   go(&mut window, "battle", "Moves");
   let moves = window.place();
   window.command("go.back");
   window.follow_wishes();
   let events = window.place();
   assert!(events.ends_with("events"), "{events}");
   window.command("go.forward");
   window.follow_wishes();
   assert_eq!(window.place(), moves);

   // The next run shows where the user was, in each page.
   let mut again = open(&place, Settings::from_file(settings.clone()));
   assert_eq!(again.place(), moves);
   let world = again.places()[0].id.clone();
   again.go_to(&world);
   assert_eq!(again.place(), events);

   // The Python editor's view shows the first tab, as the Python editor does.
   let mut python = StudioWindow::with_settings(Settings::from_file(settings));
   python.set_view(View::Python);
   python.open(&place.file(GAME));
   let go_menu = python.menus().into_iter().find(|menu| menu.label == "Go");
   assert!(
      go_menu
         .expect("the menu")
         .items
         .iter()
         .all(|item| item.label != "Back")
   );
   python.go_to("world");
   assert!(python.place().ends_with("map"));
}

#[test]
fn the_view_is_chosen_once() {
   let place = Place::new();
   let settings = || Settings::from_file(place.file("config/settings.json"));
   let mut window = StudioWindow::with_settings(settings());
   assert_eq!(window.use_chosen_view(APPLICATION), None);
   window.choose_view(APPLICATION, View::Python);
   let mut again = StudioWindow::with_settings(settings());
   assert_eq!(again.use_chosen_view(APPLICATION), Some(View::Python));
   assert_eq!(again.use_chosen_view("another"), None);
}
