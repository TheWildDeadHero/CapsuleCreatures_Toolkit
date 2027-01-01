//! Reads effect sources: owners, their handlers, statements and expressions.

use super::hooks::{MOVE_PHASES, OWNER_KINDS, PER_FOE_WORD};
use super::messages::SourceError;
use super::primitives::{ASK_KINDS, Argument, BATTLER_SETS, primitive};
use super::references::{BATTLER_SUBJECTS, GLOBAL_REFS, INPUT_SUBJECT, reference};
use super::tokens::{Token, TokenKind, number_value, tokenize};
use super::tree::{POSITION, SCHEMA_TREE};
use crate::json::{Json, repr_text};

/// Binary operators by how tightly they bind, loosest first.
const LEVELS: [&[&str]; 7] = [
   &["or"],
   &["and"],
   &["==", "!="],
   &["<", "<=", ">", ">="],
   &["<<", ">>"],
   &["+", "-"],
   &["*", "/", "%"],
];

/// Words that are operators.
pub(super) const WORD_OPERATORS: [&str; 3] = ["and", "or", "not"];

/// Tokens of the `.` and what follows it.
const PART_TOKENS: usize = 2;

/// Deepest nesting of blocks and expressions: a damaged source cannot exhaust the stack.
const MAX_NESTING: usize = 200;

/// Words a member of an owner had once, with what the message says about them.
const RETIRED_FLAGS: [(&str, &str, &str); 1] = [(
   "lock",
   "no_pp",
   "lock's no_pp is `free` now (the locked action pays no cost)",
)];

/// What reading gives.
type Parsed<T> = Result<T, SourceError>;

/// An expression before its operators get their place: the engine's messages name the token after the whole
/// expression.
enum Tree {
   /// A value.
   Leaf(Json),
   /// An operator before a value.
   Unary(&'static str, Box<Tree>),
   /// An operator between two values.
   Binary(&'static str, Box<Tree>, Box<Tree>),
}

/// Reads one source.
pub struct Parser {
   /// The source's name in messages.
   file: String,
   /// Its tokens.
   tokens: Vec<Token>,
   /// The token to read next.
   at: usize,
   /// Whether nodes get their place in the source.
   keeps_positions: bool,
   /// Blocks and expressions around the present one.
   depth: usize,
}

/// A decimal without needless zeros.
fn normalized_decimal(text: &str) -> String {
   let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
   let whole = whole.trim_start_matches('0');
   let fraction = fraction.trim_end_matches('0');
   let or_zero = |digits: &str| {
      if digits.is_empty() {
         "0".to_string()
      } else {
         digits.to_string()
      }
   };
   format!("{}.{}", or_zero(whole), or_zero(fraction))
}

/// Names joined for a message.
fn joined<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
   names.into_iter().collect::<Vec<_>>().join(", ")
}

impl Parser {
   /// Begins to read a source.
   pub fn new(text: &str, file: &str) -> Parsed<Self> {
      Ok(Self {
         file: file.to_string(),
         tokens: tokenize(text, file)?,
         at: 0,
         keeps_positions: false,
         depth: 0,
      })
   }

   /// The next token.
   pub fn peek(&self) -> &Token {
      self.peek_at(0)
   }

   /// A token further on; the end after the last.
   fn peek_at(&self, ahead: usize) -> &Token {
      &self.tokens[(self.at + ahead).min(self.tokens.len() - 1)]
   }

   /// Whether the source ends here.
   pub fn is_at_end(&self) -> bool {
      self.peek().kind == TokenKind::End
   }

   /// Whether the next token is a symbol.
   fn is_symbol(&self, text: &str) -> bool {
      let next = self.peek();
      next.kind == TokenKind::Symbol && next.text == text
   }

   /// Whether the next token is a word.
   fn is_word(&self, text: &str) -> bool {
      let next = self.peek();
      next.kind == TokenKind::Name && next.text == text
   }

   /// Goes past a word if it is next.
   fn take_word(&mut self, text: &str) -> bool {
      let is_next = self.is_word(text);
      self.at += usize::from(is_next);
      is_next
   }

   /// Goes past a symbol if it is next.
   fn take_symbol(&mut self, text: &str) -> bool {
      let is_next = self.is_symbol(text);
      self.at += usize::from(is_next);
      is_next
   }

   /// An error at the next token.
   pub fn error(&self, message: impl Into<String>) -> SourceError {
      self.error_at(message, self.at)
   }

   /// An error at a token.
   fn error_at(&self, message: impl Into<String>, at: usize) -> SourceError {
      let token = &self.tokens[at.min(self.tokens.len() - 1)];
      SourceError {
         message: message.into(),
         file: self.file.clone(),
         line: token.line,
         column: token.column,
      }
   }

   /// An error that something else was expected.
   fn expected(&self, what: &str) -> SourceError {
      let text = &self.peek().text;
      let shown = if text.is_empty() { "the end" } else { text };
      self.error(format!("expected {what}, got {}", repr_text(shown)))
   }

   /// Goes past a symbol, which must be next.
   pub fn expect(&mut self, text: &str) -> Parsed<()> {
      if self.take_symbol(text) {
         return Ok(());
      }

      Err(self.expected(&repr_text(text)))
   }

   /// Gives a node the place of a token.
   fn placed(&self, mut node: Json, at: usize) -> Json {
      if self.keeps_positions {
         let token = &self.tokens[at];
         node.set(POSITION, Json::array([token.line, token.column]));
      }

      node
   }

   /// Goes one block or expression deeper.
   fn enter(&mut self) -> Parsed<()> {
      self.depth += 1;

      if self.depth > MAX_NESTING {
         return Err(self.error("nested too deeply"));
      }

      Ok(())
   }

   /// A name. An input of a combination is one with its parts: `input.0`, `input.ROLE`, `input.METHOD.ROLE`.
   fn name(&mut self, what: &str) -> Parsed<String> {
      if self.peek().kind != TokenKind::Name {
         return Err(self.expected(what));
      }

      let name = self.peek().text.clone();
      self.at += 1;

      if name != INPUT_SUBJECT || !self.is_symbol(".") {
         return Ok(name);
      }

      let next = self.peek_at(1).clone();

      if !matches!(next.kind, TokenKind::Name | TokenKind::Number) {
         return Ok(name);
      }

      self.at += PART_TOKENS;
      let role = self.peek_at(1);

      if next.kind == TokenKind::Name && self.is_symbol(".") && role.kind == TokenKind::Name {
         let role = role.text.clone();
         self.at += PART_TOKENS;
         return Ok(format!("{INPUT_SUBJECT}.{}.{role}", next.text));
      }

      Ok(format!("{INPUT_SUBJECT}.{}", next.text))
   }

   /// A name, or a text in quotes.
   fn name_or_text(&mut self, what: &str) -> Parsed<String> {
      if !matches!(self.peek().kind, TokenKind::Name | TokenKind::Text) {
         return Err(self.expected(what));
      }

      let text = self.peek().text.clone();
      self.at += 1;
      Ok(text)
   }

   /// An expression.
   pub fn expression(&mut self) -> Parsed<Json> {
      self.enter()?;
      let tree = self.binary(0)?;
      self.depth -= 1;
      Ok(self.lowered(tree, self.at))
   }

   /// An expression's node, its operators placed at a token.
   fn lowered(&self, tree: Tree, at: usize) -> Json {
      let (operator, arguments) = match tree {
         Tree::Leaf(node) => return node,
         Tree::Unary(operator, value) => {
            let value = self.lowered(*value, at);

            if let ("neg", Json::Integer(number)) = (operator, &value) {
               return Json::Integer(-number);
            }

            (operator, vec![value])
         }
         Tree::Binary(operator, a, b) => (operator, vec![self.lowered(*a, at), self.lowered(*b, at)]),
      };
      let node = Json::object([("op", operator.into()), ("args", Json::Array(arguments))]);
      self.placed(node, at)
   }

   /// The operator of a level that is next.
   fn operator(&self, level: usize) -> Option<&'static str> {
      let next = self.peek();
      let is_operator = match next.kind {
         TokenKind::Symbol => true,
         TokenKind::Name => WORD_OPERATORS.contains(&next.text.as_str()),
         _ => false,
      };
      LEVELS[level]
         .iter()
         .find(|operator| is_operator && **operator == next.text)
         .copied()
   }

   /// Values with operators of a level or tighter ones between them.
   fn binary(&mut self, level: usize) -> Parsed<Tree> {
      if level == LEVELS.len() {
         return self.unary();
      }

      let mut tree = self.binary(level + 1)?;

      while let Some(operator) = self.operator(level) {
         self.at += 1;
         tree = Tree::Binary(operator, tree.into(), self.binary(level + 1)?.into());
      }

      Ok(tree)
   }

   /// A value, or one with `-` or `not` before it.
   fn unary(&mut self) -> Parsed<Tree> {
      let operator = if self.take_symbol("-") {
         "neg"
      } else if self.take_word("not") {
         "not"
      } else {
         return self.atom().map(Tree::Leaf);
      };
      self.enter()?;
      let value = self.unary()?;
      self.depth -= 1;
      Ok(Tree::Unary(operator, value.into()))
   }

   /// Goes past a symbol inside an expression.
   fn expect_in_expression(&mut self, symbol: &str) -> Parsed<()> {
      if self.take_symbol(symbol) {
         return Ok(());
      }

      Err(self.expected_in_expression(symbol))
   }

   /// An error that something else was expected inside an expression.
   fn expected_in_expression(&self, what: &str) -> SourceError {
      let next = self.peek();
      let got = if next.kind == TokenKind::End {
         "the end".to_string()
      } else {
         repr_text(&next.text)
      };
      self.error(format!("expected {what}, got {got}"))
   }

   /// A value without operators: a number, a name, a reference, a call or an expression in parentheses.
   fn atom(&mut self) -> Parsed<Json> {
      let start = self.at;
      let token = self.peek().clone();

      if token.kind == TokenKind::End {
         return Err(self.expected_in_expression("a value"));
      }

      self.at += 1;
      let is_operator = WORD_OPERATORS.contains(&token.text.as_str());
      let name = token.text.as_str();

      match token.kind {
         TokenKind::Number => return Ok(number_value(name).into()),
         TokenKind::Decimal => {
            let node = Json::object([("dec", normalized_decimal(name).into())]);
            return Ok(self.placed(node, start));
         }
         TokenKind::Text => return Ok(self.placed(Json::object([("name", name.into())]), start)),
         TokenKind::Symbol if name == "(" => {
            let node = self.expression()?;
            self.expect_in_expression(")")?;
            return Ok(node);
         }
         TokenKind::Name if !is_operator => {}
         _ => return Err(self.error_at(format!("unexpected {}", repr_text(name)), start)),
      }

      if name == "side" && self.take_symbol("(") {
         let subject = self.word("a subject")?;
         self.expect_in_expression(")")?;

         if !self.is_symbol(".") {
            return Err(self.error_at("side(...) needs a field (side(x).layers(c), ...)", start));
         }

         return self.reference(name, start, Some(subject));
      }

      if self.take_symbol("(") {
         let mut arguments = Vec::new();

         if !self.is_symbol(")") {
            arguments.push(self.expression()?);
         }

         while self.take_symbol(",") {
            arguments.push(self.expression()?);
         }

         self.expect_in_expression(")")?;
         let node = Json::object([("call", name.into()), ("args", Json::Array(arguments))]);
         return Ok(self.placed(node, start));
      }

      if self.is_symbol(".") {
         return self.reference(name, start, None);
      }

      let key = if BATTLER_SUBJECTS.contains(&name) {
         "subject"
      } else if reference(&GLOBAL_REFS, name).is_some() {
         "ref"
      } else {
         "name"
      };
      Ok(self.placed(Json::object([(key, name.into())]), start))
   }

   /// A word inside an expression.
   fn word(&mut self, what: &str) -> Parsed<String> {
      let next = self.peek();

      if next.kind != TokenKind::Name {
         return Err(self.error(format!("expected {what}, got {}", repr_text(&next.text))));
      }

      let text = next.text.clone();
      self.at += 1;
      Ok(text)
   }

   /// The rest of a reference: `.field.field(argument, element)`.
   fn reference(&mut self, head: &str, start: usize, of: Option<String>) -> Parsed<Json> {
      let mut node = Json::object([("ref", "".into())]);
      let mut path = head.to_string();

      if let Some(subject) = of {
         node.set("of", subject);
      }

      if head == INPUT_SUBJECT && self.peek_at(1).kind == TokenKind::Number {
         path = format!("{path}.{}", self.peek_at(1).text);
         self.at += PART_TOKENS;
      }

      while self.take_symbol(".") {
         path = format!("{path}.{}", self.word("a field name")?);
      }

      if self.take_symbol("(") {
         node.set("arg", self.reference_argument()?);

         if self.take_symbol(",") {
            let element = self.reference_argument()?;

            if element.as_integer().is_none() {
               return Err(self.error_at("a ref's second argument is an element number", self.at - 1));
            }

            node.set("index", element);
         }

         self.expect_in_expression(")")?;
      }

      node.set("ref", path);
      Ok(self.placed(node, start))
   }

   /// An argument of a reference: a name or a number.
   fn reference_argument(&mut self) -> Parsed<Json> {
      let next = self.peek();
      let argument = match next.kind {
         TokenKind::Name | TokenKind::Text => next.text.clone().into(),
         TokenKind::Number => number_value(&next.text).into(),
         _ => {
            return Err(self.error(format!(
               "expected a name or a number, got {}",
               repr_text(&next.text)
            )));
         }
      };
      self.at += 1;
      Ok(argument)
   }

   /// A comment.
   fn comment(&mut self) -> Json {
      let token = self.peek();
      let mut node = Json::object([("stmt", "comment".into()), ("text", token.text.clone().into())]);

      if token.is_trailing {
         node.set("trailing", true);
      }

      self.at += 1;
      self.placed(node, self.at - 1)
   }

   /// A whole file.
   pub fn file(&mut self) -> Parsed<Json> {
      let mut items = Vec::new();

      while !self.is_at_end() {
         if self.peek().kind != TokenKind::Comment {
            items.push(self.owner()?);
            continue;
         }

         let line = self.peek().line;
         let mut node = self.comment();

         if !node.has("trailing") && !self.is_at_end() && self.peek().line > line + 1 {
            node.set("gap", true);
         }

         items.push(node);
      }

      Ok(Json::object([
         ("schema", SCHEMA_TREE.into()),
         ("owners", Json::Array(items)),
      ]))
   }

   /// An owner with its members.
   fn owner(&mut self) -> Parsed<Json> {
      let start = self.at;
      let kinds = joined(OWNER_KINDS.iter().map(|(kind, _)| *kind));
      let kind = self.name(&format!("an owner kind ({kinds})"))?;

      if !OWNER_KINDS.iter().any(|(own, _)| *own == kind) {
         let message = format!("unknown owner kind {} ({kinds})", repr_text(&kind));
         return Err(self.error_at(message, start));
      }

      if self.peek().kind != TokenKind::Text {
         return Err(self.error("expected the owner's name as a string"));
      }

      let name = self.peek().text.clone();
      self.at += 1;
      let names = Json::object([("kind", kind.into()), ("name", name.into())]);
      let mut node = Json::object([("owner", names)]);
      let mut handlers = Vec::new();
      self.expect("{")?;

      while !self.is_symbol("}") {
         match self.peek().kind {
            TokenKind::End => return Err(self.error("missing '}' at the end of the owner")),
            TokenKind::Comment => handlers.push(self.comment()),
            _ => self.member(&mut node, &mut handlers)?,
         }
      }

      self.expect("}")?;
      node.set("handlers", Json::Array(handlers));
      Ok(self.placed(node, start))
   }

   /// A member of an owner.
   fn member(&mut self, owner: &mut Json, handlers: &mut Vec<Json>) -> Parsed<()> {
      let start = self.at;
      let word = self.name("on, point, sub, a phase, tags or announce")?;
      let mut node = match word.as_str() {
         "tags" => {
            if owner.has("tags") {
               return Err(self.error_at("tags are given twice", start));
            }

            self.expect("[")?;
            let mut tags = vec![self.name_or_text("a tag")?];

            while self.take_symbol(",") {
               tags.push(self.name_or_text("a tag")?);
            }

            self.expect("]")?;
            self.expect(";")?;
            owner.set("tags", Json::array(tags));
            return Ok(());
         }
         "announce" => {
            self.expect(";")?;
            owner.set("announce", true);
            return Ok(());
         }
         "sub" => {
            let mut node = Json::object([("sub", self.name("a sub name")?.into())]);
            node.set("body", self.block()?);
            handlers.push(self.placed(node, start));
            return Ok(());
         }
         "on" => {
            let mut node = Json::object([("on", self.name("a hook name")?.into())]);

            if self.take_word(PER_FOE_WORD) {
               node.set(PER_FOE_WORD, true);
            }

            node
         }
         "point" => Json::object([("point", self.name("a point name")?.into())]),
         phase if MOVE_PHASES.contains(&phase) => Json::object([("phase", phase.into())]),
         _ => {
            let message = format!(
               "unknown member {} (on, point, sub, {}, tags, announce)",
               repr_text(&word),
               joined(MOVE_PHASES)
            );
            return Err(self.error_at(message, start));
         }
      };

      if self.take_word("when") {
         node.set("when", self.expression()?);
      }

      node.set("body", self.block()?);
      handlers.push(self.placed(node, start));
      Ok(())
   }

   /// Statements between braces.
   fn block(&mut self) -> Parsed<Json> {
      self.enter()?;
      self.expect("{")?;
      let mut statements = Vec::new();

      while !self.is_symbol("}") {
         if self.is_at_end() {
            return Err(self.error("missing '}' at the end of a block"));
         }

         statements.push(self.statement()?);
      }

      self.expect("}")?;
      self.depth -= 1;
      Ok(Json::Array(statements))
   }

   /// A statement, or a comment.
   pub fn statement(&mut self) -> Parsed<Json> {
      let start = self.at;
      let token = self.peek();

      if token.kind == TokenKind::Comment {
         return Ok(self.comment());
      }

      if token.kind != TokenKind::Name {
         return Err(self.error(format!("expected a statement, got {}", repr_text(&token.text))));
      }

      let word = token.text.clone();
      let mut node = Json::object([("stmt", word.as_str().into())]);

      match word.as_str() {
         "let" => {
            self.at += 1;
            node.set("name", self.name("a local name")?);
            self.expect("=")?;
            node.set("value", self.expression()?);
            self.expect(";")?;
         }
         "if" => return self.if_statement(),
         "chance" => return self.chance_statement(),
         "repeat" => {
            self.at += 1;
            node.set("count", self.expression()?);

            if !self.take_word("max") {
               return Err(self.error("repeat needs `max N` (its bound)"));
            }

            if self.peek().kind != TokenKind::Number {
               return Err(self.error("repeat max takes a number"));
            }

            node.set("max", number_value(&self.peek().text));
            self.at += 1;
            node.set("body", self.block()?);
         }
         "for" => {
            self.at += 1;
            node.set("var", self.name("a loop variable")?);

            if !self.take_word("in") {
               return Err(self.error("expected `in`"));
            }

            let sets = joined(BATTLER_SETS);
            node.set("set", self.name(&format!("a battler set ({sets})"))?);
            self.expect("(")?;
            node.set("of", self.name("a subject")?);
            self.expect(")")?;
            node.set("body", self.block()?);
         }
         "call" => {
            self.at += 1;
            node.set("sub", self.name("a sub name")?);
            self.expect(";")?;
         }
         "yield" | "stop" | "fail" | "return" => {
            self.at += 1;
            self.expect(";")?;
         }
         "ask" => {
            self.at += 1;
            let kinds = joined(ASK_KINDS);
            node.set("kind", self.name(&format!("a request kind ({kinds})"))?);
            node.set("who", self.name("a subject")?);

            if !self.take_word("into") {
               return Err(self.error("expected `into NAME`"));
            }

            node.set("into", self.name("a local name")?);
            self.expect(";")?;
         }
         _ => {
            let next = self.peek_at(1);
            let is_written =
               next.kind == TokenKind::Symbol && matches!(next.text.as_str(), "=" | "+=" | "-=" | ".");

            if primitive(&word).is_none() || is_written {
               return self.assignment();
            }

            self.primitive(&word, &mut node)?;
         }
      }

      Ok(self.placed(node, start))
   }

   /// `if ... { } else if ... { } else { }`.
   fn if_statement(&mut self) -> Parsed<Json> {
      let start = self.at;
      self.enter()?;
      self.at += 1;
      let mut node = Json::object([("stmt", "if".into()), ("cond", self.expression()?)]);
      node.set("then", self.block()?);

      if self.take_word("else") {
         let rest = if self.is_word("if") {
            Json::Array(vec![self.if_statement()?])
         } else {
            self.block()?
         };
         node.set("else", rest);
      }

      self.depth -= 1;
      Ok(self.placed(node, start))
   }

   /// `chance n/m { } else { }`.
   fn chance_statement(&mut self) -> Parsed<Json> {
      let start = self.at;
      self.at += 1;
      let odds = self.expression()?;

      let (Some("/"), [n, m]) = (odds.text("op"), odds.entries("args")) else {
         return Err(self.error_at("chance takes odds n/m", start));
      };
      let mut node = Json::object([("stmt", "chance".into()), ("n", n.clone()), ("m", m.clone())]);
      node.set("body", self.block()?);

      if self.take_word("else") {
         node.set("else", self.block()?);
      }

      Ok(self.placed(node, start))
   }

   /// `target = value;`, also with `+=` and `-=`.
   fn assignment(&mut self) -> Parsed<Json> {
      let start = self.at;
      let target = self.atom()?;

      if !target.has("ref") && !target.has("name") {
         return Err(self.error_at("expected a statement", start));
      }

      let next = self.peek();

      if next.kind != TokenKind::Symbol || !matches!(next.text.as_str(), "=" | "+=" | "-=") {
         let word = repr_text(&self.tokens[start].text);
         let message = format!("expected a statement (unknown word {word})");
         return Err(self.error_at(message, start));
      }

      let operator = next.text.clone();
      self.at += 1;
      let node = Json::object([
         ("stmt", "assign".into()),
         ("target", target),
         ("op", operator.into()),
         ("value", self.expression()?),
      ]);
      self.expect(";")?;
      Ok(self.placed(node, start))
   }

   /// Whether one of some words is next.
   fn is_any_word(&self, words: &[&str]) -> bool {
      self.peek().kind == TokenKind::Name && words.contains(&self.peek().text.as_str())
   }

   /// The arguments of a statement that acts on the battle.
   fn primitive(&mut self, word: &str, node: &mut Json) -> Parsed<()> {
      let signature = primitive(word).unwrap_or_default();
      self.at += 1;

      for (key, argument) in signature {
         match argument {
            Argument::Subject => node.set(key, self.name("a subject")?),
            Argument::Side => {
               if !self.take_word("side") {
                  return Err(self.error(format!("{word} takes side(subject)")));
               }

               self.expect("(")?;
               node.set(key, self.name("a subject")?);
               self.expect(")")?;
            }
            Argument::Id(list) => node.set(key, self.name_or_text(&format!("a name from {list}"))?),
            Argument::OptionalId(list) => {
               if !self.is_symbol(";") {
                  node.set(key, self.name_or_text(&format!("a name from {list}"))?);
               }
            }
            Argument::Expression => node.set(key, self.expression()?),
            Argument::OptionalExpression => {
               let flags = match signature.last() {
                  Some((_, Argument::Flags(flags))) => *flags,
                  _ => &[],
               };

               if !self.is_symbol(";") && !self.is_any_word(flags) {
                  node.set(key, self.expression()?);
               }
            }
            Argument::Expressions => {
               let mut values = vec![self.expression()?];

               while self.take_symbol(",") {
                  values.push(self.expression()?);
               }

               node.set(key, Json::Array(values));
            }
            Argument::Flags(flags) => {
               while self.is_any_word(flags) {
                  let flag = self.peek().text.clone();

                  if node.has(&flag) {
                     return Err(self.error(format!("{flag} is given twice")));
                  }

                  node.set(&flag, true);
                  self.at += 1;
               }

               let retired = RETIRED_FLAGS
                  .iter()
                  .find(|(statement, flag, _)| *statement == word && self.is_word(flag));

               if let Some((.., message)) = retired {
                  return Err(self.error(*message));
               }
            }
            Argument::Mode(default, words) => {
               if self.is_any_word(words) {
                  node.set(key, self.peek().text.clone());
                  self.at += 1;
               } else if let Some(default) = default {
                  node.set(key, *default);
               } else {
                  let words = joined(words.iter().copied());
                  return Err(self.error(format!("{word} takes one of {words}")));
               }
            }
            Argument::Keyword(keyword) => {
               if self.take_word(keyword) {
                  node.set(key, self.expression()?);
               }
            }
            Argument::KeywordSubject(keyword) => {
               if self.take_word(keyword) {
                  node.set(key, self.name("a subject")?);
               }
            }
            Argument::KeywordId(keyword, list) => {
               if self.take_word(keyword) {
                  node.set(key, self.name_or_text(&format!("a name from {list}"))?);
               }
            }
         }
      }

      self.expect(";")
   }
}

/// The tree of a source. The name is for messages.
pub fn parse(text: &str, file: &str) -> Parsed<Json> {
   Parser::new(text, file)?.file()
}

/// The tree of a source, with the place of every node in it.
pub fn parse_with_positions(text: &str, file: &str) -> Parsed<Json> {
   let mut parser = Parser::new(text, file)?;
   parser.keeps_positions = true;
   parser.file()
}
