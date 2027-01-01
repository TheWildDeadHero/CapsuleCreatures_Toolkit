//! Writes effect logic in its one canonical form.

use super::hooks::PER_FOE_WORD;
use super::messages::SourceError;
use super::parser::WORD_OPERATORS;
use super::primitives::{Argument, function, primitive};
use super::references::{BATTLER_SUBJECTS, GLOBAL_REFS, reference};
use super::tree::owner_key;
use crate::json::{Json, format_flat, repr};

/// How far each level of a source is further in.
pub const INDENT: &str = "   ";

/// What stands between a line and the comment behind it.
const COMMENT_GAP: &str = "   ";

/// How tightly the operators bind; a higher one binds tighter.
const PRECEDENCE: [(&str, u32); 15] = [
   ("or", 1),
   ("and", 2),
   ("==", 3),
   ("!=", 3),
   ("<", 4),
   ("<=", 4),
   (">", 4),
   (">=", 4),
   ("<<", 5),
   (">>", 5),
   ("+", 6),
   ("-", 6),
   ("*", 7),
   ("/", 7),
   ("%", 7),
];

/// How tightly the odds of `chance n/m` bind.
const ODDS_PRECEDENCE: u32 = 7;

/// How tightly `-` and `not` bind.
const UNARY_PRECEDENCE: u32 = 8;

/// What writing gives.
type Written<T> = Result<T, SourceError>;

/// Whether a name can stand without quotes.
fn is_word(name: &str) -> bool {
   let mut characters = name.chars();
   characters
      .next()
      .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
      && characters.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Whether a name means something of its own in expressions.
pub(super) fn is_context_word(name: &str) -> bool {
   BATTLER_SUBJECTS.contains(&name)
      || reference(&GLOBAL_REFS, name).is_some()
      || matches!(name, "field" | "side")
}

/// A name as a source writes it where any name may stand.
pub fn format_id(name: &str) -> String {
   if is_word(name) {
      name.to_string()
   } else {
      format_flat(&name.into())
   }
}

/// A name as an expression writes it.
fn format_name(name: &str) -> String {
   let has_meaning = is_context_word(name) || WORD_OPERATORS.contains(&name) || function(name).is_some();

   if has_meaning {
      format_flat(&name.into())
   } else {
      format_id(name)
   }
}

/// A part a node must have.
fn part<'a>(node: &'a Json, key: &str) -> Written<&'a Json> {
   node
      .get(key)
      .ok_or_else(|| SourceError::placeless(repr(&key.into())))
}

/// A text a node must have.
fn text<'a>(node: &'a Json, key: &str) -> Written<&'a str> {
   let part = part(node, key)?;
   part
      .as_text()
      .ok_or_else(|| SourceError::placeless(format!("{key} is not a text: {}", repr(part))))
}

/// A list a node must have.
fn list<'a>(node: &'a Json, key: &str) -> Written<&'a [Json]> {
   let part = part(node, key)?;
   part
      .as_array()
      .map(Vec::as_slice)
      .ok_or_else(|| SourceError::placeless(format!("{key} is not a list: {}", repr(part))))
}

/// The canonical text of an expression.
pub fn format_expression(node: &Json) -> Written<String> {
   format_within(node, 0)
}

/// An expression inside another that binds this tightly.
fn format_within(node: &Json, precedence: u32) -> Written<String> {
   if let Json::Integer(number) = node {
      return Ok(number.to_string());
   }

   if node.as_object().is_none() {
      let shown = repr(node);
      return Err(SourceError::placeless(format!("not an expression: {shown}")));
   }

   if let Some(decimal) = node.text("dec") {
      return Ok(decimal.to_string());
   }

   if let Some(name) = node.text("name") {
      return Ok(format_name(name));
   }

   if let Some(subject) = node.text("subject") {
      return Ok(subject.to_string());
   }

   if let Some(path) = node.text("ref") {
      let mut out = match node.text("of") {
         Some(of) => {
            let field = path.split_once('.').map_or("", |(_, field)| field);
            format!("side({of}).{field}")
         }
         None => path.to_string(),
      };

      if let Some(argument) = node.get("arg") {
         let argument = match argument.as_text() {
            Some(name) => format_id(name),
            None => repr(argument),
         };
         out += &match node.get("index") {
            Some(index) => format!("({argument}, {})", repr(index)),
            None => format!("({argument})"),
         };
      }

      return Ok(out);
   }

   if let Some(called) = node.text("call") {
      let arguments = format_list(list(node, "args")?)?;
      return Ok(format!("{called}({arguments})"));
   }

   let operator = text(node, "op")?;
   let (own, out) = match (operator, list(node, "args")?) {
      ("not", [value, ..]) => (
         UNARY_PRECEDENCE,
         format!("not {}", format_within(value, UNARY_PRECEDENCE)?),
      ),
      ("neg", [value, ..]) => (
         UNARY_PRECEDENCE,
         format!("-{}", format_within(value, UNARY_PRECEDENCE)?),
      ),
      (_, [a, b]) => {
         let Some((_, own)) = PRECEDENCE.iter().find(|(name, _)| *name == operator) else {
            return Err(SourceError::placeless(repr(&operator.into())));
         };
         let (a, b) = (format_within(a, *own)?, format_within(b, own + 1)?);
         (*own, format!("{a} {operator} {b}"))
      }
      _ => {
         let message = format!("{operator} with a wrong number of values");
         return Err(SourceError::placeless(message));
      }
   };
   Ok(if precedence > own { format!("({out})") } else { out })
}

/// Expressions with commas between them.
fn format_list(values: &[Json]) -> Written<String> {
   let values: Vec<String> = values.iter().map(format_expression).collect::<Written<_>>()?;
   Ok(values.join(", "))
}

/// Whether a node has a flag set.
pub(super) fn has_flag(node: &Json, key: &str) -> bool {
   node.get(key).and_then(Json::as_bool).unwrap_or_default()
}

/// A statement that acts on the battle.
fn format_primitive(statement: &Json, signature: &[(&str, Argument)]) -> Written<String> {
   let mut parts = vec![text(statement, "stmt")?.to_string()];

   for (key, argument) in signature {
      let is_given = statement.has(key);

      match argument {
         Argument::Subject | Argument::Mode(..) => parts.push(text(statement, key)?.to_string()),
         Argument::Side => parts.push(format!("side({})", text(statement, key)?)),
         Argument::Expressions => parts.push(format_list(list(statement, key)?)?),
         Argument::Flags(flags) => {
            let given = flags.iter().filter(|flag| has_flag(statement, flag));
            parts.extend(given.map(|flag| flag.to_string()));
         }
         _ if !is_given => {}
         Argument::Id(_) | Argument::OptionalId(_) => parts.push(format_id(text(statement, key)?)),
         Argument::Expression | Argument::OptionalExpression => {
            parts.push(format_expression(part(statement, key)?)?);
         }
         Argument::Keyword(word) => {
            parts.push(word.to_string());
            parts.push(format_expression(part(statement, key)?)?);
         }
         Argument::KeywordSubject(word) => {
            parts.push(word.to_string());
            parts.push(text(statement, key)?.to_string());
         }
         Argument::KeywordId(word, _) => {
            parts.push(word.to_string());
            parts.push(format_id(text(statement, key)?));
         }
      }
   }

   Ok(parts.join(" "))
}

/// Writes logic line by line.
#[derive(Default)]
pub struct Formatter {
   /// The lines so far.
   pub lines: Vec<String>,
}

impl Formatter {
   /// Adds a line some steps in.
   fn push(&mut self, depth: usize, line: impl AsRef<str>) {
      self.lines.push(INDENT.repeat(depth) + line.as_ref());
   }

   /// Goes on in the last line.
   fn go_on(&mut self, text: &str) {
      match self.lines.last_mut() {
         Some(line) => line.push_str(text),
         None => self.lines.push(text.to_string()),
      }
   }

   /// A comment, on the last line if it stood behind something.
   fn comment(&mut self, node: &Json, depth: usize) {
      let text = node.text("text").unwrap_or_default();
      let text = if text.is_empty() {
         "#".to_string()
      } else {
         format!("# {text}")
      };

      if has_flag(node, "trailing") && !self.lines.is_empty() {
         self.go_on(&(COMMENT_GAP.to_string() + &text));
      } else {
         self.push(depth, text);
      }
   }

   /// Something with a block behind it.
   fn block(&mut self, head: &str, body: &[Json], depth: usize) -> Written<()> {
      self.push(depth, head);
      self.block_behind(body, depth)
   }

   /// A block behind the last line's text.
   fn block_behind(&mut self, body: &[Json], depth: usize) -> Written<()> {
      if body.is_empty() {
         self.go_on(" {}");
         return Ok(());
      }

      self.go_on(" {");

      for statement in body {
         self.statement(statement, depth + 1)?;
      }

      self.push(depth, "}");
      Ok(())
   }

   /// An `if` behind the last line's text, with what follows it.
   fn if_behind(&mut self, node: &Json, depth: usize) -> Written<()> {
      self.block_behind(list(node, "then")?, depth)?;

      if !node.has("else") {
         return Ok(());
      }

      self.go_on(" else");
      let rest = list(node, "else")?;

      match rest {
         [only] if only.text("stmt") == Some("if") => {
            self.go_on(&format!(" if {}", format_expression(part(only, "cond")?)?));
            self.if_behind(only, depth)
         }
         _ => self.block_behind(rest, depth),
      }
   }

   /// A statement.
   pub fn statement(&mut self, node: &Json, depth: usize) -> Written<()> {
      let word = text(node, "stmt")?;
      let line = match word {
         "comment" => {
            self.comment(node, depth);
            return Ok(());
         }
         "let" => {
            let value = format_expression(part(node, "value")?)?;
            format!("let {} = {value};", text(node, "name")?)
         }
         "assign" => {
            let target = format_expression(part(node, "target")?)?;
            let value = format_expression(part(node, "value")?)?;
            format!("{target} {} {value};", text(node, "op")?)
         }
         "if" => {
            self.push(depth, format!("if {}", format_expression(part(node, "cond")?)?));
            return self.if_behind(node, depth);
         }
         "chance" => {
            let n = format_within(part(node, "n")?, ODDS_PRECEDENCE)?;
            let m = format_within(part(node, "m")?, ODDS_PRECEDENCE + 1)?;
            self.block(&format!("chance {n}/{m}"), list(node, "body")?, depth)?;

            if node.has("else") {
               self.go_on(" else");
               self.block_behind(list(node, "else")?, depth)?;
            }

            return Ok(());
         }
         "repeat" => {
            let count = format_expression(part(node, "count")?)?;
            let head = format!("repeat {count} max {}", repr(part(node, "max")?));
            return self.block(&head, list(node, "body")?, depth);
         }
         "for" => {
            let (variable, set) = (text(node, "var")?, text(node, "set")?);
            let head = format!("for {variable} in {set}({})", text(node, "of")?);
            return self.block(&head, list(node, "body")?, depth);
         }
         "call" => format!("call {};", text(node, "sub")?),
         "yield" | "stop" | "fail" | "return" => format!("{word};"),
         "ask" => format!(
            "ask {} {} into {};",
            text(node, "kind")?,
            text(node, "who")?,
            text(node, "into")?
         ),
         _ => match primitive(word) {
            Some(signature) => format_primitive(node, signature)? + ";",
            None => {
               let word = repr(&word.into());
               return Err(SourceError::placeless(format!("unknown statement {word}")));
            }
         },
      };
      self.push(depth, line);
      Ok(())
   }

   /// A handler, or a comment between handlers.
   pub fn handler(&mut self, node: &Json, depth: usize) -> Written<()> {
      if node.text("stmt") == Some("comment") {
         self.comment(node, depth);
         return Ok(());
      }

      let mut head = if node.has("sub") {
         format!("sub {}", text(node, "sub")?)
      } else if node.has("on") {
         let mark = if has_flag(node, PER_FOE_WORD) {
            format!(" {PER_FOE_WORD}")
         } else {
            String::new()
         };
         format!("on {}{mark}", text(node, "on")?)
      } else if node.has("point") {
         format!("point {}", text(node, "point")?)
      } else {
         text(node, "phase")?.to_string()
      };

      if let Some(condition) = node.get("when") {
         head += &format!(" when {}", format_expression(condition)?);
      }

      self.block(&head, list(node, "body")?, depth)
   }

   /// An owner.
   pub fn owner(&mut self, node: &Json) -> Written<()> {
      let (kind, name) = owner_key(node);
      let head = format!("{kind} {}", format_flat(&name.into()));
      let members = node.entries("handlers");
      let announces = has_flag(node, "announce");

      if members.is_empty() && !node.has("tags") && !announces {
         self.push(0, head + " {}");
         return Ok(());
      }

      self.push(0, head + " {");
      let is_behind_head =
         |member: &&Json| member.text("stmt") == Some("comment") && has_flag(member, "trailing");
      let behind = members.iter().take_while(is_behind_head).count();

      for comment in &members[..behind] {
         self.comment(comment, 1);
      }

      if node.has("tags") {
         let tags: Vec<String> = list(node, "tags")?
            .iter()
            .map(|tag| format_id(tag.as_text().unwrap_or_default()))
            .collect();
         self.push(1, format!("tags [{}];", tags.join(", ")));
      }

      if announces {
         self.push(1, "announce;");
      }

      for member in &members[behind..] {
         self.handler(member, 1)?;
      }

      self.push(0, "}");
      Ok(())
   }
}

/// The canonical text of a file's tree, or of one owner's.
pub fn format(tree: &Json) -> Written<String> {
   let items = match tree.list("owners") {
      Some(items) => items.as_slice(),
      None => std::slice::from_ref(tree),
   };
   let mut formatter = Formatter::default();
   let mut previous: Option<&Json> = None;

   for item in items {
      let is_comment = item.text("stmt") == Some("comment");
      let is_behind = is_comment && has_flag(item, "trailing");
      let sticks = previous.is_some_and(|previous| {
         previous.text("stmt") == Some("comment")
            && !has_flag(previous, "trailing")
            && !has_flag(previous, "gap")
      });

      if previous.is_some() && !is_behind && !sticks {
         formatter.push(0, "");
      }

      if is_comment {
         formatter.comment(item, 0);
      } else {
         formatter.owner(item)?;
      }

      previous = Some(item);
   }

   let mut out = formatter.lines.join("\n");

   if !out.is_empty() {
      out.push('\n');
   }

   Ok(out)
}
