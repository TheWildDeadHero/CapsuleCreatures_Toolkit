//! The names a program sees: its locals and what it can read where it runs.

use super::*;

/// What code is made for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ContextKind {
   /// A handler.
   #[default]
   Handler,
   /// A sub.
   Sub,
   /// A handler of a point.
   Point,
}

/// What the checks need to know about the place code is made for.
#[derive(Clone, Default)]
pub(crate) struct Context<'a> {
   /// What messages call it.
   pub label: String,
   /// The number of the owner.
   pub owner: usize,
   /// The owner's kind.
   pub owner_kind: &'a str,
   /// The owner's name.
   pub owner_name: &'a str,
   /// The hook, phase or point; empty for a sub.
   pub hook: &'a str,
   /// The hook.
   pub spec: Option<&'static HookSpec>,
   /// Whether code may suspend here.
   pub may_yield: bool,
   /// What it is.
   pub kind: ContextKind,
   /// Loops around the present statement.
   pub repeats: usize,
   /// Whether the hook only lets logic read, modify and give verdicts.
   pub is_pure: bool,
   /// The source of the handler.
   pub file: &'a str,
}

impl Context<'_> {
   /// Whether this is a point's handler.
   pub fn is_point(&self) -> bool {
      self.kind == ContextKind::Point
   }
}

/// A local.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Local {
   /// Its slot.
   pub slot: i64,
   /// The kind of its value.
   pub kind: &'static str,
   /// The values it can have, when they are known.
   pub range: Option<Range>,
}

/// The locals in reach, block by block.
pub(crate) struct Scope {
   /// The locals of each block, outermost first.
   blocks: Vec<HashMap<String, Local>>,
   /// The next free slot.
   next: i64,
   /// The most slots used at once.
   pub(super) highest: i64,
}

impl Default for Scope {
   fn default() -> Self {
      Self {
         blocks: vec![HashMap::new()],
         next: 0,
         highest: 0,
      }
   }
}

impl Scope {
   /// A local by name.
   pub fn find(&self, name: &str) -> Option<Local> {
      self
         .blocks
         .iter()
         .rev()
         .find_map(|block| block.get(name).copied())
   }

   /// Takes slots.
   pub fn take(&mut self, count: i64) -> i64 {
      let slot = self.next;
      self.next += count;
      self.highest = self.highest.max(self.next);
      slot
   }

   /// Opens a block; the result closes it.
   pub fn open(&mut self) -> i64 {
      self.blocks.push(HashMap::new());
      self.next
   }

   /// Closes a block: its locals and their slots are free again.
   pub fn close(&mut self, mark: i64) {
      self.blocks.pop();
      self.next = mark;
   }

   /// Adds a local to the innermost block.
   pub fn insert(&mut self, name: &str, local: Local) {
      if let Some(block) = self.blocks.last_mut() {
         block.insert(name.to_string(), local);
      }
   }

   /// Forgets what values a local can have.
   pub fn forget_range(&mut self, name: &str) {
      if let Some(local) = self.blocks.iter_mut().rev().find_map(|block| block.get_mut(name)) {
         local.range = None;
      }
   }
}
