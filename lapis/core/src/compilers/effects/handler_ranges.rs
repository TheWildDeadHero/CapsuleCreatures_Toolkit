//! The values an expression of a handler can have, before the logic around it compiles.

use super::catalog::Catalog;
use super::compiler::{Compiler, Context, ContextKind};
use super::hooks::hook;
use super::references::MAX_BATTLERS;
use super::tree_path::TreePath;
use crate::compilers::ruleset::Range;
use crate::json::Json;

/// The blocks inside a statement, the main one first.
pub fn statement_blocks(statement: &str) -> &'static [&'static str] {
   match statement {
      "if" => &["then", "else"],
      "chance" => &["body", "else"],
      "repeat" | "for" => &["body"],
      _ => &[],
   }
}

/// The values an expression can have in a handler, at a place in it; nothing when that cannot be told.
pub fn range_in_handler(
   handler: &Json,
   place: &TreePath,
   expression: &Json,
   catalog: &Catalog,
) -> Option<Range> {
   let mut compiler = Compiler::new(&[], catalog, "");
   let hook_name = handler.text("on").or(handler.text("phase")).unwrap_or_default();
   compiler.context = match handler.text("point") {
      Some(point) => Context {
         hook: point,
         kind: ContextKind::Point,
         ..Context::default()
      },
      None => Context {
         hook: hook_name,
         spec: hook(hook_name),
         ..Context::default()
      },
   };
   let (statement, _) = place.split_last()?;
   let body = TreePath::default().key("body");
   declare_before(&mut compiler, handler.entries("body"), &body, &statement);
   compiler.range_of(expression)
}

/// Declares the locals of the statements before a place, those in blocks too. Tells whether the place was reached.
fn declare_before(compiler: &mut Compiler<'_>, body: &[Json], at: &TreePath, stop: &TreePath) -> bool {
   for (index, statement) in body.iter().enumerate() {
      let here = at.index(index);

      if here == *stop {
         return true;
      }

      let word = statement.text("stmt").unwrap_or_default();
      let name = |key: &str| statement.text(key).unwrap_or_default();

      match (word, statement.get("value")) {
         ("let", Some(value)) => {
            let kind = compiler.static_kind(value).unwrap_or("int");
            let range = compiler.range_of(value);
            compiler.declare(name("name"), statement, kind, range, 1);
         }
         ("for", _) => {
            let battlers = Some((0, MAX_BATTLERS - 1));
            compiler.declare(name("var"), statement, "battler", battlers, 1);
         }
         ("ask", _) => {
            compiler.declare(name("into"), statement, "int", None, 1);
         }
         ("assign", _) => {
            let target = statement.get("target").and_then(|target| target.text("name"));
            target
               .into_iter()
               .for_each(|target| compiler.scope.forget_range(target));
         }
         _ => {}
      }

      let mut blocks = statement_blocks(word).iter();

      if blocks.any(|key| declare_before(compiler, statement.entries(key), &here.key(key), stop)) {
         return true;
      }
   }

   false
}
