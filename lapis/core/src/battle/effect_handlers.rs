//! The handlers of owners of effect logic, and the first lines that stand for handlers and statements in lists.

use super::effect_sources::owner_name;
use super::project::BattleProject;
use crate::compilers::effects::hooks::PER_FOE_WORD;
use crate::compilers::effects::{Formatter, SourceError, format_expression};
use crate::error::Outcome;
use crate::json::Json;

/// The keys that say what a handler answers.
pub const MEMBER_KEYS: [&str; 4] = ["on", "phase", "point", "sub"];

/// What ends the first line of a handler or a statement.
const LINE_ENDS: [&str; 3] = [" {}", " {", ";"];

/// A handler of an owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandlerRow {
   /// Its place among the owner's handlers; comments count.
   pub index: usize,
   /// One of [`MEMBER_KEYS`].
   pub member: &'static str,
   /// The hook, phase, point or sub.
   pub name: String,
   /// Whether it runs once per foe.
   pub per_foe: bool,
   /// Its condition; empty without one.
   pub when: String,
   /// Its statements; comments count.
   pub statements: usize,
}

/// What a handler answers: the key and the name.
pub fn member_of(handler: &Json) -> Option<(&'static str, &str)> {
   let key = MEMBER_KEYS.into_iter().find(|key| handler.has(key))?;
   Some((key, handler.text(key).unwrap_or_default()))
}

/// The handlers of an owner's tree.
pub fn handler_rows(owner: &Json) -> Outcome<Vec<HandlerRow>> {
   let handlers = owner.entries("handlers").iter().enumerate();
   let row = |(index, handler): (usize, &Json)| {
      let (member, name) = member_of(handler)?;
      let when = handler.get("when").map(format_expression).transpose();
      Some(when.map_err(SourceError::into_refusal).map(|when| HandlerRow {
         index,
         member,
         name: name.to_string(),
         per_foe: handler.get(PER_FOE_WORD).is_some_and(Json::is_true),
         when: when.unwrap_or_default(),
         statements: handler.entries("body").len(),
      }))
   };
   handlers.filter_map(row).collect()
}

/// The first line a formatter wrote, without what opens a block or ends a statement.
fn first_line(node: &Json, write: impl FnOnce(&mut Formatter) -> Result<(), SourceError>) -> String {
   let mut formatter = Formatter::default();

   if write(&mut formatter).is_err() {
      return format!("? {}", node.text("stmt").unwrap_or("member"));
   }

   let line = formatter
      .lines
      .first()
      .map(|line| line.trim())
      .unwrap_or_default();
   let end = LINE_ENDS.iter().find_map(|end| line.strip_suffix(end));
   end.unwrap_or(line).to_string()
}

/// The first line of a handler, such as "on switch_in per_foe when holder.alive"; a comment is "# TEXT".
pub fn handler_line(handler: &Json) -> String {
   first_line(handler, |formatter| formatter.handler(handler, 0))
}

/// The first line of a statement without its block, such as "if holder.alive".
pub fn statement_line(statement: &Json) -> String {
   first_line(statement, |formatter| formatter.statement(statement, 0))
}

/// An owner's kind and name with the names of what its handlers answer.
pub type OwnerMembers = ((String, String), Vec<String>);

impl BattleProject {
   /// The handlers of an owner.
   pub fn logic_handlers(&self, reference: &str) -> Outcome<Vec<HandlerRow>> {
      let (source, index) = self.find_owner(reference)?;
      handler_rows(&source.owners[index].0)
   }

   /// What the handlers of every owner answer.
   pub fn logic_member_names(&self) -> Outcome<Vec<OwnerMembers>> {
      let mut found: Vec<OwnerMembers> = Vec::new();

      for source in self.shared_sources()? {
         for (owner, _) in &source.owners {
            let (kind, name) = owner_name(owner);
            let members = owner.entries("handlers").iter().filter_map(member_of);
            let members = members.map(|(_, name)| name.to_string()).collect();
            found.push(((kind.to_string(), name.to_string()), members));
         }
      }

      Ok(found)
   }
}
