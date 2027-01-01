//! The world's maps in their groups, or by the world's tree when it has one: the list at the left of the map page, with
//! its menu and questions.

use std::collections::HashSet;

use super::SessionRef;
use crate::json::Json;
use crate::studio::form::{Element, Input, Kind, MenuItem, Row, Side, Symbol};
use crate::studio::page::{Answer, Ask};
use crate::worlds::map_groups::{self, MapNode};
use crate::worlds::regions::{self, LevelKind, LevelNode};

/// The list's id.
pub(super) const MAPS: &str = "maps";

/// Starts the id of a tileset's check box.
pub(super) const TILESET_PREFIX: &str = "tileset:";

const LIST_WIDTH: i32 = 220;

/// Between the names of a group's path in a row's key; no name holds it.
const PATH_MARK: char = '\u{1F}';

/// Starts the menu entry that moves a row into a group.
const MOVE_PREFIX: &str = "move:";

/// A question in progress.
#[derive(Clone, Debug, Default)]
enum Pending {
   #[default]
   Nothing,
   AddMap(Vec<String>),
   AddGroup(Vec<String>),
   RenameGroup(Vec<String>),
}

/// What a row of the list stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Node {
   Map(String),
   Group(Vec<String>),
   /// A world, region or subregion of the world's tree: maps move into subregions, levels stay.
   Level(LevelKind, String),
}

/// A row of the list, and the rows under it.
struct Listed {
   node: Node,
   text: String,
   children: Vec<Listed>,
}

impl From<MapNode> for Listed {
   fn from(node: MapNode) -> Self {
      Self {
         node: match node.path {
            Some(path) => Node::Group(path),
            None => Node::Map(node.name.clone()),
         },
         text: node.name,
         children: node.children.into_iter().map(Self::from).collect(),
      }
   }
}

impl From<LevelNode> for Listed {
   fn from(node: LevelNode) -> Self {
      let (own, text) = match node.kind {
         Some(kind) => {
            let text = format!("{} ({})", node.name, kind.text());
            (Node::Level(kind, node.name), text)
         }
         None => (Node::Map(node.name.clone()), node.name),
      };
      Self {
         node: own,
         text,
         children: node.children.into_iter().map(Self::from).collect(),
      }
   }
}

impl Node {
   fn of_key(key: &str) -> Option<Self> {
      let (kind, rest) = key.split_once(PATH_MARK)?;

      match kind {
         "map" => Some(Self::Map(rest.to_string())),
         "group" => {
            // The top level's key holds one empty name.
            let names = rest.split(PATH_MARK).filter(|name| !name.is_empty());
            Some(Self::Group(names.map(str::to_string).collect()))
         }
         _ => LevelKind::named(kind).map(|kind| Self::Level(kind, rest.to_string())),
      }
   }

   fn key(&self) -> String {
      match self {
         Self::Map(name) => format!("map{PATH_MARK}{name}"),
         Self::Group(path) => format!("group{PATH_MARK}{}", path.join(&PATH_MARK.to_string())),
         Self::Level(kind, name) => format!("{}{PATH_MARK}{name}", kind.text()),
      }
   }

   fn is_group(&self) -> bool {
      matches!(self, Self::Group(_))
   }

   fn is_level(&self) -> bool {
      matches!(self, Self::Level(..))
   }
}

/// The map list.
pub(super) struct MapList {
   session: SessionRef,
   filter: String,
   /// Keys of the closed groups and levels; the others are open.
   collapsed: HashSet<String>,
   /// The row chosen: the map shown, or a group.
   chosen: Option<Node>,
   ask: Option<Ask>,
   pending: Pending,
}

impl MapList {
   /// The list of a session's world.
   pub(super) fn new(session: SessionRef) -> Self {
      Self {
         session,
         filter: String::new(),
         collapsed: HashSet::new(),
         chosen: None,
         ask: None,
         pending: Pending::Nothing,
      }
   }

   /// Chooses the row of the map shown.
   pub(super) fn follow_map(&mut self) {
      let shown = self.session.borrow().map_name().map(str::to_string);
      self.chosen = shown.map(Node::Map);
   }

   /// The question to ask, once.
   pub(super) fn take_ask(&mut self) -> Option<Ask> {
      self.ask.take()
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   /// The search line, the list and its buttons.
   pub(super) fn form(&self) -> Element {
      let mut rows = Vec::new();
      let wanted = self.wanted();

      for node in self.nodes() {
         self.add_rows(&node, 0, &wanted, &mut rows);
      }

      let buttons = vec![
         Element::button(
            "new_map",
            "New map...",
            "A blank map, in the group of the map or group chosen in the list",
         ),
         Element::button(
            "new_group",
            "New group...",
            "A map group (folder), inside the group chosen in the list",
         ),
      ];
      let chosen = self.chosen.as_ref().map(Node::key).unwrap_or_default();
      let list = Element::rows(MAPS, chosen, rows)
         .growing()
         .dropping_between()
         .with_tip(
            "Maps in their groups. Drag a map or group onto a group to move it there; right click for more.",
         );
      Element::group(
         Kind::Column,
         "maps_pane",
         vec![
            Element::new(Kind::Heading, "maps_heading", "Maps"),
            Element::new(Kind::Search, "filter", "Filter maps").with_value(&self.filter),
            list,
            Element::text("summary", self.session.borrow().summary()),
            Element::group(Kind::Row, "maps_buttons", buttons),
         ],
      )
      .wide(LIST_WIDTH)
   }

   /// What the filter asks for.
   fn wanted(&self) -> String {
      self.filter.trim().to_lowercase()
   }

   fn nodes(&self) -> Vec<Listed> {
      let session = self.session.borrow();
      let world = session.world();
      let manifest = world.file().data();
      let maps = world.map_names();

      if regions::has_tree(&manifest) {
         regions::map_tree(&manifest, &maps)
            .into_iter()
            .map(Listed::from)
            .collect()
      } else {
         map_groups::tree(&manifest, &maps)
            .into_iter()
            .map(Listed::from)
            .collect()
      }
   }

   /// Adds a node's rows. Tells whether the filter left any map.
   fn add_rows(&self, listed: &Listed, depth: usize, wanted: &str, rows: &mut Vec<Row>) -> bool {
      let row = Row {
         key: listed.node.key(),
         cells: vec![listed.text.clone()],
         depth,
         ..Row::default()
      };

      if let Node::Map(name) = &listed.node {
         let is_wanted = name.to_lowercase().contains(wanted);
         rows.extend(is_wanted.then_some(row));
         return is_wanted;
      }

      // While filtering, every group left is open.
      let at = rows.len();
      rows.push(Row {
         open: !wanted.is_empty() || !self.collapsed.contains(&listed.node.key()),
         symbol: Some(Symbol::Folder),
         is_group: true,
         ..row
      });
      let mut has_any = false;

      for child in &listed.children {
         has_any |= self.add_rows(child, depth + 1, wanted, rows);
      }

      if !has_any && !wanted.is_empty() {
         rows.truncate(at);
      }

      has_any
   }

   /// The nodes beside a node, itself too, and the group they are in.
   fn siblings_of(&self, wanted: &Node) -> Option<(Vec<String>, Vec<Node>)> {
      fn search(nodes: &[Listed], parent: &[String], wanted: &Node) -> Option<(Vec<String>, Vec<Node>)> {
         if nodes.iter().any(|listed| listed.node == *wanted) {
            let siblings = nodes.iter().map(|listed| listed.node.clone());
            return Some((parent.to_vec(), siblings.collect()));
         }

         nodes.iter().find_map(|listed| match &listed.node {
            Node::Group(path) => search(&listed.children, path, wanted),
            Node::Level(..) => search(&listed.children, &[], wanted),
            Node::Map(_) => None,
         })
      }

      search(&self.nodes(), &[], wanted)
   }

   /// The group a row is, or is in (empty: the top level).
   fn group_of(&self, row: Option<&Node>) -> Vec<String> {
      match row {
         Some(Node::Group(path)) => path.clone(),
         Some(Node::Level(..)) => Vec::new(),
         Some(map) => self
            .siblings_of(map)
            .map(|(parent, _)| parent)
            .unwrap_or_default(),
         None => Vec::new(),
      }
   }

   // -- what the user does -------------------------------------------------------------------------------------------

   /// Takes what the user did with one of the elements.
   pub(super) fn input(&mut self, id: &str, input: Input) {
      match (id, input) {
         ("filter", input) => self.filter = input.text().unwrap_or_default().to_string(),
         ("new_map", _) => self.ask_for_map(self.group_of(self.chosen.as_ref())),
         ("new_group", _) => self.ask_for_group(self.group_of(self.chosen.as_ref())),
         (_, Input::Value(key)) => self.choose(&key),
         (_, Input::OpenRow(key, open)) => self.open_group(&key, open),
         (_, Input::DropRow(moved, onto)) => {
            if let Some(moved) = Node::of_key(&moved) {
               self.drop_onto(&moved, Node::of_key(&onto).as_ref());
            }
         }
         (_, Input::DropBeside(moved, other, side)) => {
            if let (Some(moved), Some(other)) = (Node::of_key(&moved), Node::of_key(&other)) {
               self.drop_beside(&moved, &other, side);
            }
         }
         _ => {}
      }
   }

   fn choose(&mut self, key: &str) {
      self.chosen = Node::of_key(key);

      if let Some(Node::Map(name)) = &self.chosen {
         let mut session = self.session.borrow_mut();

         if session.map_name() != Some(name) {
            session.select_map(name);
         }
      }
   }

   fn open_group(&mut self, key: &str, open: bool) {
      // While filtering every group is open, whatever was closed before.
      if self.wanted().is_empty() {
         if open {
            self.collapsed.remove(key);
         } else {
            self.collapsed.insert(key.to_string());
         }
      }
   }

   /// Moves a row onto another: into a group, beside a map, or to the top level.
   fn drop_onto(&mut self, moved: &Node, onto: Option<&Node>) {
      if self.is_by_tree() {
         self.drop_into_subregion(moved, onto);
         return;
      }

      let target = self.group_of(onto);
      // A map lands before the one it is dropped onto, or after it when it comes from further up in the same group: its
      // own place is free by then.
      let index = match onto {
         Some(map @ Node::Map(_)) if !moved.is_group() => self.place_of(map).map(|(place, _)| place),
         _ => None,
      };

      if onto != Some(moved) {
         self.move_node(moved, &target, index);
      }
   }

   /// Moves a row above or below another: into its group, next to it when both are maps or both are groups, else to the
   /// end of its kind.
   fn drop_beside(&mut self, moved: &Node, other: &Node, side: Side) {
      if self.is_by_tree() {
         self.drop_into_subregion(moved, Some(other));
         return;
      }

      let Some((parent, _)) = self.siblings_of(other).filter(|_| moved != other) else {
         return;
      };
      let is_same_kind = moved.is_group() == other.is_group();
      let place = self.place_of(other).filter(|_| is_same_kind);
      let is_inside = |(own, _): &(Vec<String>, _)| *own == parent;
      let own_place = self
         .siblings_of(moved)
         .filter(is_inside)
         .and_then(|_| self.place_of(moved));
      let index = place.map(|(place, _)| {
         let wanted = place + usize::from(side == Side::Below);
         // A group's new place counts the group itself, a map's does not.
         let is_freed = !moved.is_group() && own_place.is_some_and(|(own, _)| own < wanted);
         wanted - usize::from(is_freed)
      });
      self.move_node(moved, &parent, index);
   }

   /// Whether the list follows the world's tree.
   fn is_by_tree(&self) -> bool {
      regions::has_tree(&self.session.borrow().world().file().data())
   }

   /// Moves a map into the subregion it is dropped onto, or the one of the map it is dropped onto. Levels move on the
   /// Regions tab only.
   fn drop_into_subregion(&mut self, moved: &Node, onto: Option<&Node>) {
      let Node::Map(map) = moved else {
         return;
      };
      let subregion = match onto {
         Some(Node::Level(LevelKind::Subregion, name)) => Some(name.clone()),
         Some(Node::Map(beside)) => {
            regions::subregion_of(&self.session.borrow().world().file().data(), beside)
         }
         _ => None,
      };

      if let Some(subregion) = subregion.filter(|_| onto != Some(moved)) {
         let mut session = self.session.borrow_mut();
         session.edit_groups("Move map", |world| {
            regions::move_map(world, map, &subregion, None)
         });
      }
   }

   /// Moves a map or a group into a group (empty: the top level), before a place among its own kind or to the end.
   fn move_node(&mut self, node: &Node, parent: &[String], index: Option<usize>) {
      let mut session = self.session.borrow_mut();

      match node {
         Node::Map(name) => {
            session.edit_groups("Move map", |world| {
               map_groups::move_map(world, name, parent, index)
            });
         }
         Node::Group(path) => {
            let is_there = path.split_last().is_some_and(|(_, old)| old == parent);

            // Dropped back where it is: nothing to do.
            if !is_there || index.is_some() {
               session.edit_groups("Move group", |world| {
                  map_groups::move_group(world, path, parent, index)
               });
            }
         }
         Node::Level(..) => {}
      }
   }

   /// A node's place among the nodes of its kind beside it, and how many there are.
   fn place_of(&self, node: &Node) -> Option<(usize, usize)> {
      let (_, siblings) = self.siblings_of(node)?;
      let same: Vec<_> = siblings
         .iter()
         .filter(|other| other.is_group() == node.is_group())
         .collect();
      let place = same.iter().position(|other| *other == node)?;
      Some((place, same.len()))
   }

   /// Moves a node one place up or down among its kind.
   fn shift(&mut self, node: &Node, down: bool) {
      let (Some((place, _)), Some((parent, _))) = (self.place_of(node), self.siblings_of(node)) else {
         return;
      };
      // A group's new place counts the group itself, a map's does not.
      let index = match (down, node.is_group()) {
         (false, _) => place.saturating_sub(1),
         (true, false) => place + 1,
         (true, true) => place + 2,
      };
      self.move_node(node, &parent, Some(index));
   }

   // -- the menu -----------------------------------------------------------------------------------------------------

   /// The menu of a row, or of the space below the rows.
   pub(super) fn menu(&self, row: Option<&str>) -> Vec<MenuItem> {
      let node = row.and_then(Node::of_key);
      let group = self.group_of(node.as_ref());
      let place = group.last().map(|name| format!(" in {name}")).unwrap_or_default();
      let mut items = vec![
         MenuItem::new("new_map", format!("New map{place}...")),
         MenuItem::new("new_group", format!("New group{place}...")),
      ];
      let Some(node) = node else {
         return items;
      };

      if node.is_level() {
         return items;
      }

      items.push(MenuItem::line());

      if node.is_group() {
         items.push(MenuItem::new("rename_group", "Rename group..."));
         items.push(MenuItem::new("remove_group", "Remove group (keeps its maps)"));
      } else if !group.is_empty() {
         items.push(MenuItem::new("take_out", "Take out of the group"));
      }

      // Maps outside the groups stand in the world's own order.
      if let Some((place, count)) = self.place_of(&node).filter(|_| !group.is_empty()) {
         items.extend((place > 0).then(|| MenuItem::new("move_up", "Move up")));
         items.extend((place + 1 < count).then(|| MenuItem::new("move_down", "Move down")));
      }

      items.push(MenuItem::submenu("Move to", self.targets_of(&node)));
      items
   }

   /// The groups a node can move into.
   fn targets_of(&self, node: &Node) -> Vec<MenuItem> {
      fn collect(nodes: &[Listed], into: &mut Vec<Vec<String>>) {
         for listed in nodes {
            if let Node::Group(path) = &listed.node {
               into.push(path.clone());
            }

            collect(&listed.children, into);
         }
      }

      let mut targets = vec![Vec::new()];
      collect(&self.nodes(), &mut targets);
      let parent = self.siblings_of(node).map(|(parent, _)| parent);
      let is_inside = |target: &[String]| match node {
         Node::Group(path) => target.starts_with(path),
         _ => false,
      };
      let entry = |target: Vec<String>| {
         let label = if target.is_empty() {
            "No group".to_string()
         } else {
            target.join(" / ")
         };
         MenuItem::new(format!("{MOVE_PREFIX}{}", Node::Group(target).key()), label)
      };
      targets
         .into_iter()
         .filter(|target| parent.as_ref() != Some(target) && !is_inside(target))
         .map(entry)
         .collect()
   }

   /// Does what the menu of a row said.
   pub(super) fn menu_chosen(&mut self, row: Option<&str>, item: &str) {
      let node = row.and_then(Node::of_key);
      let group = self.group_of(node.as_ref());

      match (item, node) {
         ("new_map", _) => self.ask_for_map(group),
         ("new_group", _) => self.ask_for_group(group),
         ("rename_group", Some(Node::Group(path))) => {
            let name = path.last().cloned().unwrap_or_default();
            self.pending = Pending::RenameGroup(path);
            self.ask = Some(ask_name("rename_group", "Rename group", &name));
         }
         ("remove_group", Some(Node::Group(path))) => {
            let mut session = self.session.borrow_mut();
            session.edit_groups("Remove group", |world| map_groups::remove(world, &path));
         }
         ("take_out", Some(node)) => self.move_node(&node, &[], None),
         ("move_up", Some(node)) => self.shift(&node, false),
         ("move_down", Some(node)) => self.shift(&node, true),
         (item, Some(node)) => {
            if let Some(Node::Group(target)) = item.strip_prefix(MOVE_PREFIX).and_then(Node::of_key) {
               self.move_node(&node, &target, None);
            }
         }
         _ => {}
      }
   }

   // -- questions ----------------------------------------------------------------------------------------------------

   fn ask_for_map(&mut self, group: Vec<String>) {
      let offered = self.session.borrow().world().tileset_names();
      let mut elements = vec![Element::line("name", "Name:", "")];

      if !offered.is_empty() {
         elements.push(Element::new(Kind::Text, "text", "Tilesets this map draws from:"));
         elements.push(tileset_boxes(&offered, &offered[..1]));
      }

      self.pending = Pending::AddMap(group);
      self.ask = Some(Ask::form("add_map", "New map", "OK", elements));
   }

   fn ask_for_group(&mut self, parent: Vec<String>) {
      self.pending = Pending::AddGroup(parent);
      self.ask = Some(ask_name("add_group", "New group", ""));
   }

   /// Takes the answer to one of the questions.
   pub(super) fn answer(&mut self, id: &str, answer: &Answer) {
      let pending = std::mem::take(&mut self.pending);
      let Some(name) = answer.name("name") else {
         return;
      };

      match (id, pending) {
         ("add_map", Pending::AddMap(group)) => {
            let ticked = answer.ticked(TILESET_PREFIX).unwrap_or_default();
            let mut chosen = self.session.borrow().world().tileset_names();
            chosen.retain(|tileset| ticked.contains(tileset));
            self.session.borrow_mut().add_map(name, &chosen, &group);
            self.follow_map();
         }
         ("add_group", Pending::AddGroup(parent)) => {
            let add = |world: &mut Json| map_groups::add(world, &parent, name);
            self.session.borrow_mut().edit_groups("New group", add);
         }
         ("rename_group", Pending::RenameGroup(path)) => self.rename_group(&path, name),
         _ => {}
      }
   }

   fn rename_group(&mut self, path: &[String], name: &str) {
      let Some((_, parent)) = path.split_last().filter(|(old, _)| *old != name) else {
         return;
      };
      let rename = |world: &mut Json| map_groups::rename(world, path, name);

      if !self.session.borrow_mut().edit_groups("Rename group", rename) {
         return;
      }

      // Closed groups inside the renamed one stay closed under the new path.
      let place = parent.len();
      let renamed = |key: String| match Node::of_key(&key) {
         Some(Node::Group(mut closed)) if closed.starts_with(path) => {
            closed[place] = name.to_string();
            Node::Group(closed).key()
         }
         _ => key,
      };
      self.collapsed = self.collapsed.drain().map(renamed).collect();

      if let Some(Node::Group(chosen)) = &mut self.chosen
         && chosen.starts_with(path)
      {
         chosen[place] = name.to_string();
      }
   }
}

/// A question for a group's name.
fn ask_name(id: &str, title: &str, name: &str) -> Ask {
   Ask::form(id, title, "OK", vec![Element::line("name", "Group name:", name)])
}

/// A check box per tileset, in a list that scrolls.
pub(super) fn tileset_boxes(offered: &[String], ticked: &[String]) -> Element {
   let one = |name: &String| Element::check(format!("{TILESET_PREFIX}{name}"), name, ticked.contains(name));
   Element::group(Kind::Scroll, "tileset_boxes", offered.iter().map(one).collect())
}
