//! The most events logic can emit: between two suspensions, and in all.

use std::collections::HashMap;

use indexmap::IndexMap;

use super::compiler::{Compiler, HANDLER_POINT};
use super::formatter::has_flag;
use super::hooks::{OWNER_KINDS, RECRUITED_HOOK, hook_index};
use super::primitives::{MAX_EFFECT_DEPTH, MAX_REPEAT, statement_events};
use super::references::MAX_POSITIONS;
use crate::json::Json;

/// Owner kinds of which a battler has one at a time: only the worst counts. Of the others all count.
const SINGLE_KINDS: [&str; 4] = ["passive", "item", "status", "weather"];

/// What marks the hook of the condition a statement names.
const OWN_MARK: &str = "own:";

/// The most events of some code, by the parts its suspensions make. A part that does not exist is `None`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Segments {
   /// Code that runs through without suspending.
   through: Option<i64>,
   /// The part up to the first suspension.
   first: Option<i64>,
   /// The largest part between two.
   inner: Option<i64>,
   /// The part after the last.
   last: Option<i64>,
}

/// A suspension.
const YIELD: Segments = Segments {
   through: None,
   first: Some(0),
   inner: None,
   last: Some(0),
};

/// The sum of two parts, when both exist.
fn sum(a: Option<i64>, b: Option<i64>) -> Option<i64> {
   Some(a? + b?)
}

impl Segments {
   /// Code that does not suspend.
   fn plain(events: i64) -> Self {
      Self {
         through: Some(events),
         first: None,
         inner: None,
         last: None,
      }
   }

   /// This code with other code after it.
   fn then(self, next: Self) -> Self {
      Self {
         through: sum(self.through, next.through),
         first: self.first.max(sum(self.through, next.first)),
         inner: self.inner.max(next.inner).max(sum(self.last, next.first)),
         last: next.last.max(sum(self.last, next.through)),
      }
   }

   /// This code or other code.
   fn or(self, other: Self) -> Self {
      Self {
         through: self.through.max(other.through),
         first: self.first.max(other.first),
         inner: self.inner.max(other.inner),
         last: self.last.max(other.last),
      }
   }

   /// This code up to some times.
   fn repeated(self, count: i64) -> Self {
      let all = (0..count).fold(Self::plain(0), |total, _| total.then(self));
      Self::plain(0).or(all)
   }

   /// The largest part.
   pub fn worst(self) -> i64 {
      [self.through, self.first, self.inner, self.last]
         .into_iter()
         .flatten()
         .fold(0, i64::max)
   }
}

/// What was worked out already.
#[derive(Default)]
pub(super) struct Costs {
   /// The events of a program at a depth of effects within effects.
   programs: HashMap<(usize, i64), Segments>,
   /// The events of all handlers of a hook at a depth.
   hooks: HashMap<(&'static str, i64), i64>,
}

impl Costs {
   /// The events of a program.
   pub fn program(&mut self, compiler: &Compiler<'_>, index: usize, depth: i64) -> Segments {
      if let Some(known) = self.programs.get(&(index, depth)) {
         return *known;
      }

      // What leads back here counts once.
      self.programs.insert((index, depth), Segments::plain(0));
      let body = compiler.programs[index].node.entries("body");
      let events = self.body(compiler, body, depth, index, false);
      self.programs.insert((index, depth), events);
      events
   }

   /// The events of a block. In a loop, a hit suspends after it.
   fn body(
      &mut self,
      compiler: &Compiler<'_>,
      body: &[Json],
      depth: i64,
      index: usize,
      is_repeated: bool,
   ) -> Segments {
      body.iter().fold(Segments::plain(0), |total, statement| {
         total.then(self.statement(compiler, statement, depth, index, is_repeated))
      })
   }

   /// The events of a statement.
   fn statement(
      &mut self,
      compiler: &Compiler<'_>,
      statement: &Json,
      depth: i64,
      index: usize,
      is_repeated: bool,
   ) -> Segments {
      let word = statement.text("stmt").unwrap_or_default();
      let mut inside = |key: &str, is_repeated: bool| {
         self.body(compiler, statement.entries(key), depth, index, is_repeated)
      };

      match word {
         "if" => inside("then", is_repeated).or(inside("else", is_repeated)),
         "chance" => inside("body", is_repeated).or(inside("else", is_repeated)),
         "repeat" => {
            let bound = statement.integer("max").unwrap_or(1);
            let rounds = if (1..=MAX_REPEAT).contains(&bound) {
               bound
            } else {
               1
            };
            inside("body", true).repeated(rounds)
         }
         "for" => inside("body", is_repeated).repeated(MAX_POSITIONS),
         "call" => {
            let name = statement.text("sub").unwrap_or_default();
            let owner = compiler.programs[index].owner;

            match compiler.subs.get(&(owner, name)) {
               Some(target) if !compiler.cyclic.contains(target) => self.program(compiler, *target, depth),
               _ => Segments::plain(0),
            }
         }
         "yield" => YIELD,
         "ask" => asked(),
         _ => {
            let Some((own, hooks)) = statement_events(word) else {
               return Segments::plain(0);
            };
            let events = own + self.triggered(compiler, statement, hooks, depth, index);

            match (word, statement.text("mode")) {
               ("switch", Some("ask" | "pass")) => asked().then(Segments::plain(events)),
               ("damage", _) if is_repeated => Segments::plain(events).then(YIELD),
               _ => Segments::plain(events),
            }
         }
      }
   }

   /// The events of what a statement sets off.
   fn triggered(
      &mut self,
      compiler: &Compiler<'_>,
      statement: &Json,
      hooks: &[&'static str],
      depth: i64,
      index: usize,
   ) -> i64 {
      let word = statement.text("stmt").unwrap_or_default();
      let mut total = 0;

      if word == "reset_stages" {
         total += compiler.catalog.count("stages") as i64;
      }

      for hook in hooks {
         if *hook == "before_damage" && word == "damage_hp" && !has_flag(statement, "typed") {
            continue;
         }

         if *hook == RECRUITED_HOOK {
            let owner = compiler.owners[compiler.programs[index].owner].name;
            total += self.own(compiler, "items", Some(owner), &[hook], depth + 1);
            continue;
         }

         let Some((list, which)) = hook.strip_prefix(OWN_MARK).and_then(|own| own.split_once(':')) else {
            total += self.hook(compiler, hook, depth + 1);
            continue;
         };
         let key = match list {
            "statuses" => "status",
            "volatiles" => "volatile",
            "weathers" => "weather",
            _ => "condition",
         };
         // The weather that ends can be any.
         let name = statement
            .text(key)
            .filter(|_| (list, which) != ("weathers", "end"));
         let hooks: &[&str] = if which == "start" {
            &["start", "already"]
         } else {
            &[which]
         };
         total += self.own(compiler, list, name, hooks, depth + 1);
      }

      total
   }

   /// The events of an owner's handlers of a hook.
   fn handlers(&mut self, compiler: &Compiler<'_>, owner: usize, hook: &str, depth: i64) -> i64 {
      let number = hook_index(hook).map(|index| index as i64);
      compiler.owners[owner]
         .handlers
         .iter()
         .filter(|handler| handler.flags & HANDLER_POINT == 0 && Some(handler.hook) == number)
         .map(|handler| self.program(compiler, handler.program as usize, depth).worst())
         .sum()
   }

   /// The most events of one of some hooks of the owners of a list, or of the one with a name.
   fn own(
      &mut self,
      compiler: &Compiler<'_>,
      list: &str,
      name: Option<&str>,
      hooks: &[&str],
      depth: i64,
   ) -> i64 {
      if depth > MAX_EFFECT_DEPTH {
         return 0;
      }

      let kind = OWNER_KINDS
         .iter()
         .find(|(_, own)| *own == Some(list))
         .map_or("", |(kind, _)| *kind);
      let mut worst = 0;

      for (index, owner) in compiler.owners.iter().enumerate() {
         if owner.kind != kind || name.is_some_and(|name| owner.name != name) {
            continue;
         }

         for hook in hooks {
            worst = worst.max(self.handlers(compiler, index, hook, depth));
         }
      }

      worst
   }

   /// The most events all handlers of a hook emit together.
   fn hook(&mut self, compiler: &Compiler<'_>, hook: &'static str, depth: i64) -> i64 {
      if depth > MAX_EFFECT_DEPTH {
         return 0;
      }

      if let Some(known) = self.hooks.get(&(hook, depth)) {
         return *known;
      }

      self.hooks.insert((hook, depth), 0);
      let mut kinds: IndexMap<&str, i64> = IndexMap::new();

      for (index, owner) in compiler.owners.iter().enumerate() {
         if owner.kind == "move" {
            continue;
         }

         let events = self.handlers(compiler, index, hook, depth);
         let total = kinds.entry(owner.kind).or_default();
         *total = if SINGLE_KINDS.contains(&owner.kind) {
            events.max(*total)
         } else {
            *total + events
         };
      }

      let total = kinds.values().sum();
      self.hooks.insert((hook, depth), total);
      total
   }
}

/// The events of a request: it is shown, then the run waits.
fn asked() -> Segments {
   let (events, _) = statement_events("ask").unwrap_or_default();
   Segments::plain(events).then(YIELD)
}
