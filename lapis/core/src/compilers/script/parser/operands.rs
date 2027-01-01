//! Values, objects, texts and conditions.

use super::super::language::{LEVEL_WORDS, OBJECT_WORDS, SELF_LETTERS, index_in};
use super::super::lexer::TokenKind;
use super::super::tree::{Condition, Operand, Test, Text, TextSource, Value};
use super::{Parsed, Parser};
use crate::json::repr_text;

/// The word of one of the game's text buffers.
const TEXT_BUFFER_WORD: &str = "buffer";

impl Parser<'_> {
   /// Reads "WORD(NAME)", the word's bracket next.
   fn in_brackets(&mut self, what: &str) -> Parsed<String> {
      self.expect("(")?;
      let name = self.name(what)?;
      self.expect(")")?;
      Ok(name)
   }

   /// Reads "var(NAME)".
   pub(super) fn variable(&mut self) -> Parsed<String> {
      self.expect("var")?;
      self.in_brackets("a variable name")
   }

   /// Reads "-> var(NAME)".
   pub(super) fn result(&mut self) -> Parsed<String> {
      self.expect("->")?;
      self.variable()
   }

   /// Reads "-> var(NAME)" where it stands.
   pub(super) fn maybe_result(&mut self) -> Parsed<Option<String>> {
      if self.accept("->") {
         self.variable().map(Some)
      } else {
         Ok(None)
      }
   }

   /// Reads "flag(NAME)".
   pub(super) fn flag(&mut self) -> Parsed<String> {
      self.expect("flag")?;
      self.in_brackets("a flag name")
   }

   /// Whether the next token is a word with a bracket after it.
   fn is_call_of(&self, word: &str) -> bool {
      self.is_at(word) && self.look(1).text == "("
   }

   /// Reads a value.
   pub(super) fn operand(&mut self) -> Parsed<Operand> {
      let place = self.place();
      let token = self.peek().clone();
      let make = |value| Ok(Operand::new(&place, value));

      match token.kind {
         TokenKind::Number => return make(Value::Number(self.number()?)),
         TokenKind::Reference => {
            self.take();
            return make(Value::Asset(token.text));
         }
         _ => {}
      }

      if self.is_call_of("var") {
         return make(Value::Variable(self.variable()?));
      }

      if self.is_call_of("map") {
         self.take();
         return make(Value::Map(self.in_brackets("a map name")?));
      }

      if LEVEL_WORDS.contains(&token.text.as_str()) && self.look(1).text == "(" {
         self.take();
         let name = self.in_brackets(&format!("a {} name", token.text))?;
         return make(Value::Level(token.text, name));
      }

      if self.is_call_of("script") {
         self.take();
         return make(Value::Script(self.in_brackets("a script name")?));
      }

      if let Some(takes_object) = self.language.query_takes_object(&token.text) {
         self.take();
         let mut object = None;

         if takes_object {
            self.expect("(")?;
            object = Some(Box::new(self.object()?));
            self.expect(")")?;
         }

         return make(Value::Query(token.text, object));
      }

      match token.text.as_str() {
         "yes" | "true" => {
            self.take();
            make(Value::Number(1))
         }
         "no" | "false" => {
            self.take();
            make(Value::Number(0))
         }
         name if token.kind == TokenKind::Name && !self.language.is_keyword(name) => {
            self.take();
            make(Value::Constant(token.text))
         }
         other => self.error(format!(
            "expected a value (number, constant, var(...), yes / no), found {}",
            repr_text(other)
         )),
      }
   }

   /// Some values one after another.
   pub(super) fn operands(&mut self, count: usize) -> Parsed<Vec<Operand>> {
      (0..count).map(|_| self.operand()).collect()
   }

   /// Reads a map object: `self`, `player`, another object word or a value.
   pub(super) fn object(&mut self) -> Parsed<Operand> {
      let place = self.place();
      let token = self.peek().clone();
      let constant = if self.is_at("self") {
         Some("kObjectSelf")
      } else if self.is_at("player") {
         Some("kObjectPlayer")
      } else if token.kind == TokenKind::Name && self.look(1).text != "(" {
         OBJECT_WORDS
            .iter()
            .find(|(word, _)| *word == token.text)
            .map(|(_, constant)| *constant)
      } else {
         None
      };
      let Some(constant) = constant else {
         return self.operand();
      };
      self.take();
      Ok(Operand {
         object: Some(token.text),
         ..Operand::number(&place, self.language.constant(constant))
      })
   }

   /// Reads "self(A)", a self switch.
   pub(super) fn self_switch(&mut self) -> Parsed<u8> {
      self.expect("self")?;
      self.expect("(")?;
      let place = self.place();
      let letter = self.name("a self switch letter (A-D)")?;
      let Some(index) = index_in(&SELF_LETTERS, &letter) else {
         let shown = repr_text(&letter);
         return self.error_at(&place, format!("self switches are A, B, C and D, not {shown}"));
      };
      self.expect(")")?;
      Ok(index as u8)
   }

   /// Whether a text starts some tokens ahead.
   pub(super) fn is_text(&self, ahead: usize) -> bool {
      let token = self.look(ahead);
      token.kind == TokenKind::Text
         || (token.kind == TokenKind::Reference && token.text.starts_with("text:"))
         || (token.text == TEXT_BUFFER_WORD && self.look(ahead + 1).text == "(")
   }

   /// Reads a text: in quotes, "text:KEY" or "buffer(N)".
   pub(super) fn text(&mut self) -> Parsed<Text> {
      let place = self.place();

      if !self.is_text(0) {
         return self.error("expected a text: \"...\", text:key or buffer(N)");
      }

      let token = self.take();
      let source = match token.kind {
         TokenKind::Text => TextSource::Inline(token.text),
         TokenKind::Reference => TextSource::Asset(token.text),
         _ => {
            self.expect("(")?;
            let index = self.number()?;
            self.expect(")")?;
            TextSource::Buffer(index)
         }
      };
      Ok(Text { place, source })
   }

   /// Reads a condition.
   pub(super) fn condition(&mut self) -> Parsed<Condition> {
      let mut left = self.all_of()?;

      while self.is_at("||") {
         let place = self.place();
         self.take();
         let test = Test::Or(Box::new(left), Box::new(self.all_of()?));
         left = Condition { place, test };
      }

      Ok(left)
   }

   fn all_of(&mut self) -> Parsed<Condition> {
      let mut left = self.single_condition()?;

      while self.is_at("&&") {
         let place = self.place();
         self.take();
         let test = Test::And(Box::new(left), Box::new(self.single_condition()?));
         left = Condition { place, test };
      }

      Ok(left)
   }

   fn single_condition(&mut self) -> Parsed<Condition> {
      let place = self.place();

      if self.accept("!") {
         let test = Test::Not(Box::new(self.single_condition()?));
         return Ok(Condition { place, test });
      }

      if self.accept("(") {
         let inside = self.condition()?;
         self.expect(")")?;
         return Ok(inside);
      }

      if self.is_at("flag") {
         let test = Test::Flag(self.flag()?);
         return Ok(Condition { place, test });
      }

      if self.is_call_of("self") {
         let test = Test::SelfSwitch(self.self_switch()?);
         return Ok(Condition { place, test });
      }

      let left = self.operand()?;
      let place = self.place();

      if !self.language.words("Compare").contains(&self.peek().text) {
         return self.error("expected a comparison (== != < <= > >=)");
      }

      let operator = self.take().text;
      let test = Test::Compare(operator, Box::new(left), Box::new(self.operand()?));
      Ok(Condition { place, test })
   }
}
