//! Places in a tree of effect logic: the keys and the places in lists that lead to a node.

use std::fmt;

use crate::json::{Json, repr_text};

/// Joins the steps of a path written as text; no key holds it.
const JOINT: char = '/';

/// A step of a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
   /// To the value of a key.
   Key(String),
   /// To an entry of a list.
   Index(usize),
}

/// The steps from a tree down to a node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreePath(Vec<Step>);

impl TreePath {
   /// The path in a text such as "handlers/0/body".
   pub fn read(text: &str) -> Self {
      let steps = text.split(JOINT).filter(|step| !step.is_empty());
      let step = |step: &str| match step.parse() {
         Ok(index) => Step::Index(index),
         Err(_) => Step::Key(step.to_string()),
      };
      Self(steps.map(step).collect())
   }

   /// Its steps.
   pub fn steps(&self) -> &[Step] {
      &self.0
   }

   /// How many steps it has.
   pub fn len(&self) -> usize {
      self.0.len()
   }

   /// Whether it is the tree itself.
   pub fn is_empty(&self) -> bool {
      self.0.is_empty()
   }

   /// The path with a key more.
   pub fn key(&self, key: &str) -> Self {
      let mut longer = self.clone();
      longer.0.push(Step::Key(key.to_string()));
      longer
   }

   /// The path with a place in a list more.
   pub fn index(&self, index: usize) -> Self {
      let mut longer = self.clone();
      longer.0.push(Step::Index(index));
      longer
   }

   /// The path without its last step, and that step.
   pub fn split_last(&self) -> Option<(Self, &Step)> {
      let (last, rest) = self.0.split_last()?;
      Some((Self(rest.to_vec()), last))
   }

   /// The first steps of the path.
   pub fn first(&self, count: usize) -> Self {
      Self(self.0.iter().take(count).cloned().collect())
   }

   /// The path without its first steps.
   pub fn without_first(&self, count: usize) -> Self {
      Self(self.0.iter().skip(count).cloned().collect())
   }

   /// The path that goes on from the end of another.
   pub fn behind(&self, start: &Self) -> Self {
      Self(start.0.iter().chain(&self.0).cloned().collect())
   }

   /// Whether it starts with another path.
   pub fn starts_with(&self, other: &Self) -> bool {
      self.0.starts_with(&other.0)
   }

   /// The node it leads to.
   pub fn node<'a>(&self, tree: &'a Json) -> Option<&'a Json> {
      self.0.iter().try_fold(tree, |node, step| match step {
         Step::Key(key) => node.get(key),
         Step::Index(index) => node.as_array()?.get(*index),
      })
   }

   /// The node it leads to, to change.
   pub fn node_mut<'a>(&self, tree: &'a mut Json) -> Option<&'a mut Json> {
      self.0.iter().try_fold(tree, |node, step| match step {
         Step::Key(key) => node.get_mut(key),
         Step::Index(index) => node.as_array_mut()?.get_mut(*index),
      })
   }

   /// The path as messages show it.
   pub fn shown(&self) -> String {
      let steps: Vec<String> = self.0.iter().map(Step::shown).collect();
      format!("[{}]", steps.join(", "))
   }
}

impl Step {
   /// The step as messages show it.
   pub fn shown(&self) -> String {
      match self {
         Self::Key(key) => repr_text(key),
         Self::Index(index) => index.to_string(),
      }
   }
}

impl fmt::Display for TreePath {
   fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
      for (at, step) in self.0.iter().enumerate() {
         if at > 0 {
            write!(out, "{JOINT}")?;
         }

         match step {
            Step::Key(key) => out.write_str(key)?,
            Step::Index(index) => write!(out, "{index}")?,
         }
      }

      Ok(())
   }
}
