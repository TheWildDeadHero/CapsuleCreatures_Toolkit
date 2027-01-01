//! Changes to an owner's tree of effect logic: its statements, their expressions and their other fields.

use super::effect_owners::parse_statement;
use crate::compilers::effects::hooks::PER_FOE_WORD;
use crate::compilers::effects::primitives::{ASK_KINDS, Argument, BATTLER_SETS, primitive};
use crate::compilers::effects::{Parser, SourceError, Step, TreePath, format_expression, without_positions};
use crate::error::Outcome;
use crate::json::{self, Json, repr_text};
use crate::python_text::{BY_PREFIX, stripped, whole_number};
use crate::refuse;

/// The operators of an assignment.
const ASSIGNMENTS: [&str; 3] = ["=", "+=", "-="];

/// What a field's text is when a flag is set.
pub const FLAG_IS_SET: &str = "1";

/// What a field of a statement holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
   /// An expression.
   Expression,
   /// An expression, or nothing.
   OptionalExpression,
   /// Expressions with commas between them.
   Expressions,
   /// A battler.
   Subject,
   /// A battler, or nothing.
   OptionalSubject,
   /// A name the logic itself makes.
   Name,
   /// A whole number.
   Number,
   /// A name of a list.
   Id(&'static str),
   /// A name of a list, or nothing.
   OptionalId(&'static str),
   /// A word that is there or not.
   Flag,
   /// One of some words.
   Choice(&'static [&'static str]),
}

impl FieldKind {
   /// Whether the field can be left empty.
   pub fn is_optional(self) -> bool {
      matches!(
         self,
         Self::OptionalExpression | Self::OptionalSubject | Self::OptionalId(_) | Self::Flag
      )
   }

   /// Whether it holds one expression.
   pub fn is_expression(self) -> bool {
      matches!(self, Self::Expression | Self::OptionalExpression)
   }

   /// The words it is one of; empty for free text.
   pub fn choices(self) -> &'static [&'static str] {
      match self {
         Self::Choice(words) => words,
         _ => &[],
      }
   }
}

/// A field of a statement: its key and what it holds.
pub type Field = (&'static str, FieldKind);

/// The fields of the statements that are part of the language itself.
fn control_fields(word: &str) -> Option<&'static [Field]> {
   use FieldKind::{Choice, Expression, Name, Number, Subject};
   let fields: &[Field] = match word {
      "let" => &[("name", Name), ("value", Expression)],
      "assign" => &[
         ("target", Expression),
         ("op", Choice(&ASSIGNMENTS)),
         ("value", Expression),
      ],
      "if" => &[("cond", Expression)],
      "chance" => &[("n", Expression), ("m", Expression)],
      "repeat" => &[("count", Expression), ("max", Number)],
      "for" => &[("var", Name), ("set", Choice(&BATTLER_SETS)), ("of", Subject)],
      "call" => &[("sub", Name)],
      "ask" => &[("kind", Choice(&ASK_KINDS)), ("who", Subject), ("into", Name)],
      _ => return None,
   };
   Some(fields)
}

/// The fields of a statement.
pub fn statement_fields(word: &str) -> Vec<Field> {
   if let Some(fields) = control_fields(word) {
      return fields.to_vec();
   }

   let mut fields = Vec::new();

   for &(key, argument) in primitive(word).into_iter().flatten() {
      let kind = match argument {
         Argument::Subject | Argument::Side => FieldKind::Subject,
         Argument::Id(list) => FieldKind::Id(list),
         Argument::OptionalId(list) | Argument::KeywordId(_, list) => FieldKind::OptionalId(list),
         Argument::Expression => FieldKind::Expression,
         Argument::OptionalExpression | Argument::Keyword(_) => FieldKind::OptionalExpression,
         Argument::Expressions => FieldKind::Expressions,
         Argument::Mode(_, words) => FieldKind::Choice(words),
         Argument::KeywordSubject(_) => FieldKind::OptionalSubject,
         Argument::Flags(words) => {
            fields.extend(words.iter().map(|word| (*word, FieldKind::Flag)));
            continue;
         }
      };
      fields.push((key, kind));
   }

   fields
}

/// The tree of an expression in a text.
pub fn parse_expression(text: &str) -> Outcome<Json> {
   let read = || -> Result<Json, SourceError> {
      let mut parser = Parser::new(text, "expression")?;
      let expression = parser.expression()?;

      if !parser.is_at_end() {
         let left = repr_text(&parser.peek().text);
         return Err(parser.error(format!("unexpected {left} after the expression")));
      }

      Ok(expression)
   };
   Ok(without_positions(&read().map_err(SourceError::into_refusal)?))
}

/// The text of an expression.
pub fn expression_text(node: &Json) -> Outcome<String> {
   format_expression(node).map_err(SourceError::into_refusal)
}

/// The parts of a text between the commas outside of brackets.
fn comma_parts(text: &str) -> Vec<&str> {
   let mut depth = 0_i32;
   text
      .split(|letter| {
         depth += match letter {
            '(' => 1,
            ')' => -1,
            _ => 0,
         };
         letter == ',' && depth == 0
      })
      .collect()
}

/// Refuses a path that leads nowhere.
fn check_path(tree: &Json, path: &TreePath) -> Outcome<()> {
   let missing = (1..=path.len()).find(|count| path.first(*count).node(tree).is_none());

   if let Some(count) = missing {
      let stop = path.steps()[count - 1].shown();
      refuse!("no node at {} (stopped at {stop})", path.shown());
   }

   Ok(())
}

/// The node at a path.
pub fn node_at<'a>(tree: &'a Json, path: &TreePath) -> Outcome<&'a Json> {
   check_path(tree, path)?;
   Ok(path.node(tree).unwrap_or(tree))
}

/// The node at a path, to change.
fn node_at_mut<'a>(tree: &'a mut Json, path: &TreePath) -> Outcome<&'a mut Json> {
   check_path(tree, path)?;

   match path.node_mut(tree) {
      Some(node) => Ok(node),
      None => refuse!("no node at {}", path.shown()),
   }
}

/// The block at a path.
fn block_at<'a>(tree: &'a mut Json, path: &TreePath) -> Outcome<&'a mut Vec<Json>> {
   match node_at_mut(tree, path)?.as_array_mut() {
      Some(block) => Ok(block),
      None => refuse!("{} is not a block", path.shown()),
   }
}

/// The path of the block a statement is in, and its place there.
fn place_in_block(tree: &Json, path: &TreePath) -> Outcome<(TreePath, usize)> {
   let Some((block, Step::Index(index))) = path.split_last() else {
      refuse!(
         "{} is not a statement's path (it ends with its index in a block)",
         path.shown()
      );
   };
   let statements = node_at(tree, &block)?.as_array();

   if statements.is_none_or(|statements| *index >= statements.len()) {
      refuse!("no statement at {}", path.shown());
   }

   Ok((block, *index))
}

/// Puts a statement into a block, before the one at a place or at the end. Gives its place.
pub fn insert_statement(
   tree: &mut Json,
   block: &TreePath,
   index: Option<usize>,
   statement: Json,
) -> Outcome<usize> {
   let block = block_at(tree, block)?;

   if !statement.has("stmt") {
      refuse!("a statement node has \"stmt\"");
   }

   let index = index.unwrap_or(block.len()).min(block.len());
   block.insert(index, statement);
   Ok(index)
}

/// Puts a statement written as text into a block. Gives its place.
pub fn insert_statement_text(
   tree: &mut Json,
   block: &TreePath,
   index: Option<usize>,
   text: &str,
) -> Outcome<usize> {
   block_at(tree, block)?;
   insert_statement(tree, block, index, parse_statement(text)?)
}

/// Takes a statement out. Gives it.
pub fn delete_statement(tree: &mut Json, path: &TreePath) -> Outcome<Json> {
   let (block, index) = place_in_block(tree, path)?;
   Ok(block_at(tree, &block)?.remove(index))
}

/// Moves a statement up or down its block. Tells whether it moved.
pub fn move_statement(tree: &mut Json, path: &TreePath, moves_down: bool) -> Outcome<bool> {
   let (block, index) = place_in_block(tree, path)?;
   let block = block_at(tree, &block)?;
   let other = if moves_down {
      Some(index + 1).filter(|other| *other < block.len())
   } else {
      index.checked_sub(1)
   };

   if let Some(other) = other {
      block.swap(index, other);
   }

   Ok(other.is_some())
}

/// Moves a statement into a block, before the one at a place or at the end; both are meant as they are before the
/// move. Gives its new path.
pub fn move_statement_to(
   tree: &mut Json,
   path: &TreePath,
   block: &TreePath,
   index: Option<usize>,
) -> Outcome<TreePath> {
   if block.starts_with(path) {
      refuse!("a statement cannot go into its own blocks");
   }

   let (source, from) = place_in_block(tree, path)?;
   let count = block_at(tree, block)?.len();
   let mut index = index.unwrap_or(count).min(count);

   if source == *block && from < index {
      index -= 1;
   }

   // Statements behind the moved one, and the blocks in them, are a place further up once it is out.
   let block = match block.steps().get(source.len()) {
      Some(Step::Index(own)) if block.starts_with(&source) && *own > from => {
         let inside = block.without_first(source.len() + 1);
         inside.behind(&source.index(own - 1))
      }
      _ => block.clone(),
   };
   let statement = delete_statement(tree, path)?;
   block_at(tree, &block)?.insert(index, statement);
   Ok(block.index(index))
}

/// Puts an expression at a path, such as a handler's "when"; nothing takes an optional one out.
pub fn set_expression(tree: &mut Json, path: &TreePath, expression: Option<Json>) -> Outcome<()> {
   let Some((holder, step)) = path.split_last() else {
      refuse!("an expression's path ends with its key");
   };
   let shown = holder.shown();
   let holder = node_at_mut(tree, &holder)?;

   match (step, expression) {
      (Step::Key(key), Some(expression)) if holder.as_object().is_some() => holder.set(key, expression),
      (Step::Key(key), None) if holder.as_object().is_some() => {
         holder.remove(key);
      }
      (step, expression) => {
         let Some(items) = holder.as_array_mut() else {
            refuse!("no node at {shown}");
         };
         let Some(expression) = expression else {
            refuse!("only an optional key can be removed");
         };
         let item = match step {
            Step::Index(index) => items.get_mut(*index),
            Step::Key(_) => None,
         };

         match item {
            Some(item) => *item = expression,
            None => refuse!("no element {} at {shown}", step.shown()),
         }
      }
   }

   Ok(())
}

/// Sets whether a handler runs once per foe.
pub fn set_per_foe(handler: &mut Json, is_per_foe: bool) {
   if is_per_foe {
      handler.set(PER_FOE_WORD, true);
   } else {
      handler.remove(PER_FOE_WORD);
   }
}

/// A field's text; empty when it is not given.
pub fn field_text(statement: &Json, key: &str, kind: FieldKind) -> Outcome<String> {
   let Some(value) = statement.get(key) else {
      return Ok(String::new());
   };

   if kind == FieldKind::Flag {
      return Ok(if value.is_true() { FLAG_IS_SET } else { "" }.to_string());
   }

   if kind.is_expression() {
      return expression_text(value);
   }

   if kind == FieldKind::Expressions {
      let parts = value.as_array().into_iter().flatten().map(expression_text);
      return Ok(parts.collect::<Outcome<Vec<_>>>()?.join(", "));
   }

   Ok(json::plain(value))
}

/// Sets a field from its text; without text an optional one goes.
pub fn set_field(tree: &mut Json, path: &TreePath, (key, kind): Field, text: &str) -> Outcome<()> {
   let node = node_at_mut(tree, path)?;

   if node.as_object().is_none() {
      refuse!("no statement at {}", path.shown());
   }

   let text = stripped(text);

   if text.is_empty() {
      if !kind.is_optional() {
         refuse!("{key} needs a value");
      }

      node.remove(key);
      return Ok(());
   }

   let value = match kind {
      FieldKind::Flag => Json::Bool(true),
      FieldKind::Expression | FieldKind::OptionalExpression => parse_expression(text)?,
      FieldKind::Expressions => {
         let parts = comma_parts(text).into_iter().map(parse_expression);
         Json::Array(parts.collect::<Outcome<Vec<_>>>()?)
      }
      FieldKind::Number => match whole_number(text, BY_PREFIX).and_then(|own| i64::try_from(own).ok()) {
         Some(number) => number.into(),
         None => refuse!("{key}: a whole number (got {})", repr_text(text)),
      },
      _ => {
         let choices = kind.choices();

         if !choices.is_empty() && !choices.contains(&text) {
            refuse!("{key}: one of {} (got {})", choices.join(", "), repr_text(text));
         }

         text.into()
      }
   };
   node.set(key, value);
   Ok(())
}
