//! Declarations at the top level of a source.

use super::super::language::{CONDITION_KINDS, DEFAULT_LIFETIME, TYPES};
use super::super::lexer::TokenKind;
use super::super::tree::{
   Declaration, DeclarationKind, NativeDeclaration, Trigger, VariableDeclaration, Variant,
};
use super::{Parsed, Parser, shown};

/// The words of declarations that are no keywords, with what follows the name.
const LOOSE_DECLARATIONS: [(&str, &str); 3] = [("movement", "{"), ("mart", "{"), ("step", ";")];

impl Parser<'_> {
   /// Reads one declaration.
   pub(super) fn declaration(&mut self) -> Parsed<Declaration> {
      let place = self.place();
      let word = self.peek().text.clone();
      let is_word = self.peek().kind == TokenKind::Name;
      let named = |name, kind| Declaration {
         place: place.clone(),
         name,
         kind,
      };

      match word.as_str() {
         "flag" if is_word => {
            self.take();
            let name = self.name("a flag name")?;
            let lifetime = if self.accept(":") {
               self.lifetime()?
            } else {
               DEFAULT_LIFETIME.to_string()
            };
            self.expect(";")?;
            Ok(named(name, DeclarationKind::Flag(lifetime)))
         }
         "var" if is_word => {
            self.take();
            let name = self.name("a variable name")?;
            Ok(named(name, DeclarationKind::Variable(self.variable_type()?)))
         }
         "const" if is_word => {
            self.take();
            let name = self.name("a constant name")?;
            self.expect("=")?;
            let value = self.number()?;
            self.expect(";")?;
            Ok(named(name, DeclarationKind::Constant(value)))
         }
         "native" if is_word => {
            self.take();
            let name = self.name("a native name")?;
            Ok(named(name, DeclarationKind::Native(self.native_type()?)))
         }
         "script" if is_word => {
            self.take();
            let name = self.name("a script name")?;
            Ok(named(name, DeclarationKind::Script(self.block()?)))
         }
         "map_scripts" if is_word => {
            self.take();
            let name = self.name("a map name")?;
            Ok(named(name, DeclarationKind::MapScripts(self.triggers()?)))
         }
         "when" if is_word => {
            let variant = self.variant()?;
            let body = self.declaration_block()?;
            let other = if self.accept("else") {
               self.declaration_block()?
            } else {
               Vec::new()
            };
            Ok(named(String::new(), DeclarationKind::When(variant, body, other)))
         }
         _ => self.loose_declaration(named),
      }
   }

   /// Reads a declaration whose word is no keyword.
   fn loose_declaration(
      &mut self,
      named: impl Fn(String, DeclarationKind) -> Declaration,
   ) -> Parsed<Declaration> {
      let starts = |(word, after): &&(&str, &str)| {
         self.is_at(word) && self.look(1).kind == TokenKind::Name && self.look(2).text == *after
      };

      match LOOSE_DECLARATIONS.iter().find(starts) {
         Some(("movement", _)) => {
            self.take();
            let name = self.name("a movement name")?;
            Ok(named(name, DeclarationKind::Movement(self.route_steps()?)))
         }
         Some(("mart", _)) => {
            self.take();
            let name = self.name("a mart name")?;
            self.expect("{")?;
            let goods = if self.is_at("}") { Vec::new() } else { self.separated(Self::operand)? };
            self.expect("}")?;
            Ok(named(name, DeclarationKind::Mart(goods)))
         }
         Some(_) => {
            self.take();
            let name = self.name("a route step name")?;
            self.expect(";")?;
            Ok(named(name, DeclarationKind::Step))
         }
         None => self.error(format!(
            "expected a declaration (flag, var, const, native, script, map_scripts, when, movement, mart, step), \
             found {}",
            shown(self.peek())
         )),
      }
   }

   /// Reads ": TYPE [LIFETIME] [LOW..HIGH];".
   fn variable_type(&mut self) -> Parsed<VariableDeclaration> {
      self.expect(":")?;
      let word = self.peek().text.clone();
      let Some((type_name, width, lowest, highest)) = TYPES.into_iter().find(|(name, ..)| *name == word)
      else {
         return self.error("expected a type: u8, u16 or u32");
      };
      self.take();

      let language = self.language;
      let has_lifetime = language.lifetimes().contains(&self.peek().text);
      let lifetime = if has_lifetime {
         self.lifetime()?
      } else {
         DEFAULT_LIFETIME.to_string()
      };
      let mut range = None;

      if self.peek().kind == TokenKind::Number {
         let low = self.number()?;
         self.expect("..")?;
         range = Some((low, self.number()?));
      }

      self.expect(";")?;
      Ok(VariableDeclaration {
         type_name: type_name.to_string(),
         lifetime,
         width,
         range,
         lowest,
         highest,
      })
   }

   /// Reads "(NAME, ...) [-> value] [waits];".
   fn native_type(&mut self) -> Parsed<NativeDeclaration> {
      self.expect("(")?;
      let parameters = if self.is_at(")") {
         Vec::new()
      } else {
         self.separated(|parser| parser.name("a parameter name"))?
      };
      self.expect(")")?;
      let returns = self.accept("->");

      if returns {
         self.expect("value")?;
      }

      let waits = self.accept("waits");
      self.expect(";")?;
      Ok(NativeDeclaration {
         parameters,
         returns,
         waits,
      })
   }

   /// Reads the entries of a map's scripts.
   fn triggers(&mut self) -> Parsed<Vec<Trigger>> {
      self.expect("{")?;
      let mut entries = Vec::new();

      while !self.accept("}") {
         let place = self.place();
         let kinds = self.language.words("TriggerKind");

         if !kinds.contains(&self.peek().text) {
            return self.error(format!("expected {}", kinds.join(", ")));
         }

         let kind = self.kind_of("TriggerKind")?;
         let has_condition = CONDITION_KINDS.contains(&kind.text.as_str());
         let condition = if has_condition {
            Some(self.condition()?)
         } else {
            None
         };
         self.expect("->")?;
         let script = self.name("a script name")?;
         self.expect(";")?;
         entries.push(Trigger {
            place,
            kind,
            condition,
            script,
         });
      }

      Ok(entries)
   }

   fn declaration_block(&mut self) -> Parsed<Vec<Declaration>> {
      self.expect("{")?;
      let mut body = Vec::new();

      while !self.accept("}") {
         body.push(self.declaration()?);
      }

      Ok(body)
   }

   /// Reads the words of each step of "{ step; step; }".
   pub(super) fn route_steps(&mut self) -> Parsed<Vec<Vec<String>>> {
      self.expect("{")?;
      let mut steps = Vec::new();

      while !self.accept("}") {
         let mut words = Vec::new();

         while !self.is_at(";") && !self.is_at("}") {
            let place = self.place();
            let token = self.take();

            if token.kind == TokenKind::End {
               return self.error_at(&place, "expected ';' before the end of the file");
            }

            words.push(token.text);
         }

         self.accept(";");

         if !words.is_empty() {
            steps.push(words);
         }
      }

      Ok(steps)
   }

   fn lifetime(&mut self) -> Parsed<String> {
      if !self.language.lifetimes().contains(&self.peek().text) {
         return self.error("expected a lifetime: permanent, daily, area or map");
      }

      Ok(self.take().text)
   }

   /// Reads "when [not] game(NAME, ...)" or "when [not] glitch("ID")".
   pub(super) fn variant(&mut self) -> Parsed<Variant> {
      let place = self.place();
      self.expect("when")?;
      let is_negated = self.accept("not");

      if self.is_at("glitch") && self.look(1).text == "(" {
         self.take();
         self.expect("(")?;

         if self.peek().kind != TokenKind::Text || self.peek().text.is_empty() {
            return self.error("glitch(...) names a glitch id as a string");
         }

         let glitch = self.take().text;
         self.expect(")")?;
         return Ok(Variant {
            place,
            is_negated,
            games: Vec::new(),
            glitch: Some(glitch),
         });
      }

      self.expect("game")?;
      self.expect("(")?;
      let games = self.separated(|parser| parser.name("a game name"))?;
      self.expect(")")?;
      Ok(Variant {
         place,
         is_negated,
         games,
         glitch: None,
      })
   }
}
