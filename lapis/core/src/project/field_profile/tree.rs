//! The frame and its parts as a tree: stages, hooks and choices whose first branch that holds runs. A node's path has
//! an item's place, then a branch's place in it, then an item's in the branch, and so on.

use super::{END, FRAME, HOOK, PART, PARTS, is_identifier};
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;

const FIRST: &str = "first";

const WHEN: &str = "when";

const DO: &str = "do";

const ELSE: &str = "else";

/// A node of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
   /// Where it is.
   pub path: Vec<usize>,
   /// What the user reads.
   pub label: String,
   /// Whether it is a choice or a branch.
   pub is_group: bool,
}

/// Whether a path names a branch; else it names an item, or the whole list when it is empty.
fn is_branch(path: &[usize]) -> bool {
   !path.is_empty() && path.len().is_multiple_of(2)
}

fn label_of(item: &Json) -> String {
   if item.as_object().is_some() {
      return "first of".to_string();
   }

   let text = plain(item);

   if text == END {
      "end the frame".to_string()
   } else if let Some(name) = text.strip_prefix(HOOK) {
      format!("hook {name}")
   } else if let Some(name) = text.strip_prefix(PART) {
      format!("part {name}")
   } else {
      text
   }
}

/// The key of a branch's items.
fn items_key(branch: &Json) -> &'static str {
   if branch.has(ELSE) { ELSE } else { DO }
}

fn list_nodes(items: &[Json], above: &[usize], nodes: &mut Vec<Node>) {
   for (i, item) in items.iter().enumerate() {
      let path = [above, &[i]].concat();
      nodes.push(Node {
         path: path.clone(),
         label: label_of(item),
         is_group: item.as_object().is_some(),
      });

      for (b, branch) in item.entries(FIRST).iter().enumerate() {
         let path = [path.as_slice(), &[b]].concat();
         let label = if branch.has(ELSE) {
            ELSE.to_string()
         } else {
            format!("when {}", branch.get(WHEN).map_or_else(|| "?".to_string(), plain))
         };
         nodes.push(Node {
            path: path.clone(),
            label,
            is_group: true,
         });
         list_nodes(branch.entries(items_key(branch)), &path, nodes);
      }
   }
}

/// Every node of the frame, or of a part, in order.
pub fn nodes(data: &Json, part: Option<&str>) -> Vec<Node> {
   let items = match part {
      Some(part) => data
         .get(PARTS)
         .map(|parts| parts.entries(part))
         .unwrap_or_default(),
      None => data.entries(FRAME),
   };
   let mut nodes = Vec::new();
   list_nodes(items, &[], &mut nodes);
   nodes
}

/// The frame's items, or a part's.
fn root<'a>(data: &'a mut Json, part: Option<&str>) -> Outcome<&'a mut Vec<Json>> {
   let Some(part) = part else {
      return Ok(data.list_or_new(FRAME));
   };

   match data.get_mut(PARTS).and_then(|parts| parts.list_mut(part)) {
      Some(items) => Ok(items),
      None => refuse!("the profile has no part {}", repr_text(part)),
   }
}

/// The items or branches a path is among: what is at the path without its last place.
fn siblings<'a>(data: &'a mut Json, path: &[usize], part: Option<&str>) -> Outcome<&'a mut Vec<Json>> {
   let mut list = root(data, part)?;
   let above = path.split_last().map(|(_, above)| above).unwrap_or_default();

   for (depth, place) in above.iter().enumerate() {
      let node = list.get_mut(*place);
      let inside = node.and_then(|node| {
         let key = if depth.is_multiple_of(2) {
            FIRST
         } else {
            items_key(node)
         };
         node.list_mut(key)
      });
      list = match inside {
         Some(inside) => inside,
         None => refuse!("no node at {path:?}"),
      };
   }

   Ok(list)
}

/// The node at a path.
fn node<'a>(data: &'a mut Json, path: &[usize], part: Option<&str>) -> Outcome<&'a mut Json> {
   let place = path.last().copied().unwrap_or(usize::MAX);

   match siblings(data, path, part)?.get_mut(place) {
      Some(node) => Ok(node),
      None => refuse!("no node at {path:?}"),
   }
}

/// Adds an item after the one a path names, at the end of the branch it names, or at the end of the frame. Gives its
/// path.
pub fn insert_item(data: &mut Json, at: &[usize], item: Json, part: Option<&str>) -> Outcome<Vec<usize>> {
   let list = if is_branch(at) {
      at
   } else {
      at.split_last().map_or(at, |(_, above)| above)
   };

   if !list.is_empty() {
      node(data, list, part)?;
   }

   if at.is_empty() || is_branch(at) {
      // The place asked for does not matter: only the list it is in.
      let items = siblings(data, &[at, &[0]].concat(), part)?;
      items.push(item);
      return Ok([at, &[items.len() - 1]].concat());
   }

   let (place, above) = (at[at.len() - 1] + 1, &at[..at.len() - 1]);
   let items = siblings(data, at, part)?;
   items.insert(place.min(items.len()), item);
   Ok([above, &[place]].concat())
}

/// A choice with one branch.
pub fn new_choice(condition: &str) -> Json {
   Json::object([(FIRST, Json::array([new_branch(condition)]))])
}

fn new_branch(condition: &str) -> Json {
   Json::object([(WHEN, condition.into()), (DO, Json::Array(Vec::new()))])
}

/// Adds a branch to the choice a path names or is in: before the one for everything else, or that one itself when
/// there is no condition. Gives its path.
pub fn add_branch(
   data: &mut Json,
   at: &[usize],
   condition: Option<&str>,
   part: Option<&str>,
) -> Outcome<Vec<usize>> {
   let choice = if is_branch(at) { &at[..at.len() - 1] } else { at };
   let branches = match choice {
      [] => None,
      choice => node(data, choice, part)?.list_mut(FIRST),
   };
   let Some(branches) = branches else {
      refuse!("select a choice or one of its branches");
   };
   let has_else = branches.last().is_some_and(|branch| branch.has(ELSE));

   if condition.is_none() && has_else {
      refuse!("the choice has an else branch already");
   }

   let branch = condition.map_or_else(|| Json::object([(ELSE, Json::Array(Vec::new()))]), new_branch);
   let place = branches.len() - usize::from(has_else);
   branches.insert(place, branch);
   Ok([choice, &[place]].concat())
}

/// Changes the condition of a branch.
pub fn set_condition(data: &mut Json, at: &[usize], condition: &str, part: Option<&str>) -> Outcome<()> {
   if is_branch(at) {
      let branch = node(data, at, part)?;

      if branch.has(WHEN) {
         branch.set(WHEN, condition);
         return Ok(());
      }
   }

   refuse!("select a when branch")
}

/// Takes out an item or a branch with everything in it.
pub fn remove(data: &mut Json, at: &[usize], part: Option<&str>) -> Outcome<()> {
   let Some(place) = at.last() else {
      refuse!("select an item or a branch");
   };
   node(data, at, part)?;
   siblings(data, at, part)?.remove(*place);
   Ok(())
}

/// Moves an item or a branch one place among its siblings; the branch for everything else stays last. Gives its new
/// path.
pub fn move_node(data: &mut Json, at: &[usize], down: bool, part: Option<&str>) -> Outcome<Vec<usize>> {
   let Some((place, above)) = at.split_last() else {
      return Ok(Vec::new());
   };
   node(data, at, part)?;
   let siblings = siblings(data, at, part)?;
   let other = if down {
      Some(place + 1)
   } else {
      place.checked_sub(1)
   };
   let Some(other) = other.filter(|other| *other < siblings.len()) else {
      return Ok(at.to_vec());
   };
   let is_else = |place: usize| siblings[place].has(ELSE);

   if is_branch(at) && (is_else(*place) || is_else(other)) {
      return Ok(at.to_vec());
   }

   siblings.swap(*place, other);
   Ok([above, &[other]].concat())
}

// -- parts ------------------------------------------------------------------------------------------------------------

/// The names of the profile's parts.
pub fn part_names(data: &Json) -> Vec<String> {
   let parts = data.get(PARTS).and_then(Json::as_object);
   parts
      .into_iter()
      .flatten()
      .filter(|(_, items)| items.as_array().is_some())
      .map(|(name, _)| name.clone())
      .collect()
}

fn runs_part(items: &[Json], name: &str) -> bool {
   items.iter().any(|item| {
      let is_own = item.as_text().and_then(|text| text.strip_prefix(PART)) == Some(name);
      let mut branches = item.entries(FIRST).iter();
      is_own || branches.any(|branch| runs_part(branch.entries(items_key(branch)), name))
   })
}

/// Adds an empty part.
pub fn add_part(data: &mut Json, name: &str) -> Outcome<()> {
   let own = name.trim();

   if !is_identifier(own) {
      refuse!("{}: a part is named by a lower-case identifier", repr_text(name));
   }

   let parts = data.object_or_new(PARTS);

   if parts.has(own) {
      refuse!("the profile has a part {} already", repr_text(own));
   }

   parts.set(own, Json::Array(Vec::new()));
   Ok(())
}

/// Takes out a part that the frame does not run.
pub fn remove_part(data: &mut Json, name: &str) -> Outcome<()> {
   root(data, Some(name))?;

   if runs_part(data.entries(FRAME), name) {
      refuse!(
         "the frame runs the part {}: remove its \"part:{name}\" first",
         repr_text(name)
      );
   }

   data.object_or_new(PARTS).remove(name);
   super::drop_empty(data, PARTS);
   Ok(())
}
