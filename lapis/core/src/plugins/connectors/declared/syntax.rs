//! The expressions of Python that a connector's declarations are made of.

use super::lines::{Word, words_of};

/// An expression.
#[derive(Clone, Debug)]
pub enum Expression {
   /// A number, a text, true, false or nothing.
   Value(Word),
   /// A name.
   Name(String),
   /// A list, a tuple or a set.
   List(Vec<Argument>),
   /// A dictionary.
   Dictionary(Vec<(Self, Self)>),
   /// Texts and values joined to one text.
   Filled(Vec<Self>),
   /// Something of an object.
   Attribute(Box<Self>, String),
   /// An entry.
   Entry(Box<Self>, Box<Self>),
   /// A call.
   Call(Box<Self>, Vec<Argument>),
   /// "-" or "not".
   One(&'static str, Box<Self>),
   /// Two values and what is between them.
   Two(&'static str, Box<Self>, Box<Self>),
   /// One value or another.
   Choice {
      /// What decides.
      condition: Box<Self>,
      /// The value when it is true.
      yes: Box<Self>,
      /// The value otherwise.
      no: Box<Self>,
   },
   /// A value for every item of a list.
   Each {
      /// The key, for a dictionary.
      key: Option<Box<Self>>,
      /// The value.
      value: Box<Self>,
      /// What the items are called.
      names: Vec<String>,
      /// The items.
      items: Box<Self>,
      /// Which items count.
      condition: Option<Box<Self>>,
   },
}

/// A value given to a call, or an item of a list.
#[derive(Clone, Debug)]
pub enum Argument {
   /// By its place.
   Plain(Expression),
   /// "*list": every item.
   Spread(Expression),
   /// "name=value".
   Named(String, Expression),
   /// "**dictionary": every entry.
   SpreadNamed(Expression),
}

/// The operators between two values, from the ones that bind least.
const LEVELS: [&[&str]; 7] = [
   &["or"],
   &["and"],
   &[],
   &["==", "!=", "<=", ">=", "<", ">", "in", "not in"],
   &["<<", ">>"],
   &["+", "-"],
   &["*", "//", "/", "%"],
];

/// The level of "not".
const NOT_LEVEL: usize = 2;

/// The level of comparisons.
const COMPARING_LEVEL: usize = 3;

/// The words of an expression while it is read.
pub struct Parser<'a> {
   words: &'a [Word],
   at: usize,
}

impl<'a> Parser<'a> {
   /// Starts at the first word.
   pub fn new(words: &'a [Word]) -> Self {
      Self { words, at: 0 }
   }

   /// Whether every word was read.
   pub fn is_at_end(&self) -> bool {
      self.at == self.words.len()
   }

   fn peek(&self) -> Option<&'a Word> {
      self.words.get(self.at)
   }

   /// Whether the next word is a sign or a keyword; then it is taken.
   pub fn takes(&mut self, text: &str) -> bool {
      let is_next = match self.peek() {
         Some(Word::Sign(sign)) => *sign == text,
         Some(Word::Name(name)) => name == text,
         _ => false,
      };
      self.at += usize::from(is_next);
      is_next
   }

   /// A name.
   pub fn name(&mut self) -> Option<String> {
      let Some(Word::Name(name)) = self.peek() else {
         return None;
      };
      self.at += 1;
      Some(name.clone())
   }

   /// Names with commas between them, in brackets or not.
   pub fn names(&mut self) -> Option<Vec<String>> {
      let is_closed = self.takes("(");
      let mut names = vec![self.name()?];

      while self.takes(",") {
         match self.name() {
            Some(name) => names.push(name),
            None => break,
         }
      }

      (!is_closed || self.takes(")")).then_some(names)
   }

   /// A value, or a tuple without brackets.
   pub fn values(&mut self) -> Option<Expression> {
      let first = self.expression()?;

      if !self.takes(",") {
         return Some(first);
      }

      let mut items = vec![Argument::Plain(first)];

      while !self.is_at_end() {
         items.push(Argument::Plain(self.expression()?));

         if !self.takes(",") {
            break;
         }
      }

      Some(Expression::List(items))
   }

   /// An expression.
   pub fn expression(&mut self) -> Option<Expression> {
      let yes = self.level(0)?;

      if !self.takes("if") {
         return Some(yes);
      }

      let condition = self.level(0)?;

      if !self.takes("else") {
         return None;
      }

      let no = self.expression()?;
      Some(Expression::Choice {
         condition: Box::new(condition),
         yes: Box::new(yes),
         no: Box::new(no),
      })
   }

   fn sign_of(&mut self, level: usize) -> Option<&'static str> {
      let start = self.at;

      for sign in LEVELS[level] {
         let is_there = sign.split(' ').all(|word| self.takes(word));

         if is_there {
            return Some(sign);
         }

         self.at = start;
      }

      None
   }

   fn level(&mut self, level: usize) -> Option<Expression> {
      if level == LEVELS.len() {
         return self.one();
      }

      if level == NOT_LEVEL && self.takes("not") {
         return Some(Expression::One("not", Box::new(self.level(level)?)));
      }

      let mut left = self.level(level + 1)?;

      while let Some(sign) = self.sign_of(level) {
         let right = self.level(level + 1)?;

         // "a < b < c" is no comparison of two values.
         if level == COMPARING_LEVEL
            && matches!(&left, Expression::Two(own, ..) if LEVELS[level].contains(own))
         {
            return None;
         }

         left = Expression::Two(sign, Box::new(left), Box::new(right));
      }

      Some(left)
   }

   fn one(&mut self) -> Option<Expression> {
      if self.takes("-") {
         return Some(Expression::One("-", Box::new(self.one()?)));
      }

      let mut value = self.atom()?;

      loop {
         if self.takes(".") {
            value = Expression::Attribute(Box::new(value), self.name()?);
         } else if self.takes("(") {
            value = Expression::Call(Box::new(value), self.arguments(")")?);
         } else if self.takes("[") {
            let entry = self.expression()?;

            if !self.takes("]") {
               return None;
            }

            value = Expression::Entry(Box::new(value), Box::new(entry));
         } else {
            return Some(value);
         }
      }
   }

   fn atom(&mut self) -> Option<Expression> {
      let word = self.peek()?;
      self.at += 1;

      match word {
         Word::Whole(_) | Word::Decimal(_) => Some(Expression::Value(word.clone())),
         Word::Text(_) | Word::Filled(_) => {
            self.at -= 1;
            self.texts()
         }
         Word::Name(name) => match name.as_str() {
            "lambda" | "await" | "yield" => None,
            _ => Some(Expression::Name(name.clone())),
         },
         Word::Sign("(") => {
            let is_empty = self.takes(")");

            if is_empty {
               return Some(Expression::List(Vec::new()));
            }

            let first = self.item()?;

            if let Argument::Plain(value) = &first {
               if let Some(each) = self.each(None, value) {
                  return self.takes(")").then_some(each);
               }

               if self.takes(")") {
                  return Some(value.clone());
               }
            }

            self.takes(",").then_some(())?;
            let mut items = vec![first];
            items.extend(self.arguments(")")?);
            Some(Expression::List(items))
         }
         Word::Sign("[") => self.list(),
         Word::Sign("{") => self.dictionary(),
         _ => None,
      }
   }

   /// Texts one after another, which are one text.
   fn texts(&mut self) -> Option<Expression> {
      let mut parts = Vec::new();

      while let Some(word @ (Word::Text(_) | Word::Filled(_))) = self.peek() {
         self.at += 1;

         match word {
            Word::Filled(text) => parts.extend(filled(text)?),
            _ => parts.push(Expression::Value(word.clone())),
         }
      }

      match parts.as_slice() {
         [Expression::Value(_)] => parts.pop(),
         _ => Some(Expression::Filled(parts)),
      }
   }

   fn item(&mut self) -> Option<Argument> {
      if self.takes("*") {
         return self.expression().map(Argument::Spread);
      }

      if self.takes("**") {
         return self.expression().map(Argument::SpreadNamed);
      }

      let start = self.at;

      if let Some(name) = self.name()
         && self.takes("=")
      {
         return Some(Argument::Named(name, self.expression()?));
      }

      self.at = start;
      self.expression().map(Argument::Plain)
   }

   /// What is between two brackets, the opening one read before.
   pub fn arguments(&mut self, end: &str) -> Option<Vec<Argument>> {
      let mut items = Vec::new();

      while !self.takes(end) {
         let item = self.item()?;
         let each = match &item {
            Argument::Plain(value) => self.each(None, value),
            _ => None,
         };
         items.push(each.map_or(item, Argument::Plain));

         if !self.takes(",") {
            return self.takes(end).then_some(items);
         }
      }

      Some(items)
   }

   /// "for NAMES in ITEMS if CONDITION" after a value.
   fn each(&mut self, key: Option<&Expression>, value: &Expression) -> Option<Expression> {
      if !self.takes("for") {
         return None;
      }

      let names = self.names()?;

      if !self.takes("in") {
         return None;
      }

      let items = self.level(0)?;
      let condition = if self.takes("if") {
         Some(Box::new(self.level(0)?))
      } else {
         None
      };
      Some(Expression::Each {
         key: key.cloned().map(Box::new),
         value: Box::new(value.clone()),
         names,
         items: Box::new(items),
         condition,
      })
   }

   fn list(&mut self) -> Option<Expression> {
      let start = self.at;

      if let Some(Argument::Plain(value)) = self.item()
         && let Some(each) = self.each(None, &value)
      {
         return self.takes("]").then_some(each);
      }

      self.at = start;
      self.arguments("]").map(Expression::List)
   }

   fn dictionary(&mut self) -> Option<Expression> {
      let mut entries = Vec::new();

      while !self.takes("}") {
         let key = self.expression()?;

         if !self.takes(":") {
            // A set.
            let mut items = vec![Argument::Plain(key)];

            if self.takes(",") {
               items.extend(self.arguments("}")?);
            } else if !self.takes("}") {
               return None;
            }

            return Some(Expression::List(items));
         }

         let value = self.expression()?;

         if entries.is_empty()
            && let Some(each) = self.each(Some(&key), &value)
         {
            return self.takes("}").then_some(each);
         }

         entries.push((key, value));

         if !self.takes(",") {
            return self.takes("}").then_some(Expression::Dictionary(entries));
         }
      }

      Some(Expression::Dictionary(entries))
   }
}

/// The parts of a text with values in braces.
fn filled(text: &str) -> Option<Vec<Expression>> {
   let mut parts = Vec::new();
   let mut plain = String::new();
   let mut rest = text;

   while let Some(at) = rest.find(['{', '}']) {
      plain.push_str(&rest[..at]);
      let brace = &rest[at..=at];
      rest = &rest[at + 1..];

      if let Some(after) = rest.strip_prefix(brace) {
         plain.push_str(brace);
         rest = after;
         continue;
      }

      let end = rest.find('}').filter(|_| brace == "{")?;
      let inside = &rest[..end];

      // A format after ":" or "!" is not read here.
      if inside.contains(['!', ':', '{']) {
         return None;
      }

      parts.push(Expression::Value(Word::Text(std::mem::take(&mut plain))));
      let words = words_of(inside)?;
      let mut parser = Parser::new(&words);
      parts.push(parser.expression()?);
      parser.is_at_end().then_some(())?;
      rest = &rest[end + 1..];
   }

   plain.push_str(rest);
   parts.push(Expression::Value(Word::Text(plain)));
   Some(parts)
}
