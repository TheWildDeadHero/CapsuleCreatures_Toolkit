//! Statements of scripts.

use super::super::language::{
   DIRECTIONS, FACE_WORDS, MESSAGE_BOX_KINDS, MESSAGE_FLAGS, MESSAGE_POSITIONS, index_in,
};
use super::super::lexer::TokenKind;
use super::super::tree::{Action, Case, Operand, RoleName, Route, Statement, Value, Warp};
use super::{Parsed, Parser, shown};

/// How the value of a variable is changed.
const ASSIGNMENTS: [&str; 8] = ["=", "+=", "-=", "*=", "/=", "%=", "|=", "&="];

/// What may stand after a route's object or movement.
const ROUTE_WORDS: [&str; 3] = ["repeat", "skip", "nowait"];

/// The transition a warp has when it names none.
pub(super) const DEFAULT_TRANSITION: &str = "default";

/// Camera speed when a scroll gives none.
const DEFAULT_SCROLL_SPEED: i64 = 2;

/// The bag's statements: the word, whether it takes a count, whether it needs a variable.
const ITEM_STATEMENTS: [(&str, bool, bool); 6] = [
   ("give_item", true, false),
   ("take_item", true, false),
   ("count_item", false, true),
   ("item_room", true, true),
   ("item_pocket", false, true),
   ("item_pc", true, true),
];

/// The statements that move a creature into or out of the boxes.
const BOX_STATEMENTS: [&str; 2] = ["deposit_box", "withdraw_box"];

/// The statements that only give a value.
const ASKING_STATEMENTS: [&str; 4] = ["count_boxed", "open_boxes", "open_bag", "time_of_day"];

impl Parser<'_> {
   /// Reads "{ statements }".
   pub(super) fn block(&mut self) -> Parsed<Vec<Statement>> {
      self.expect("{")?;
      let mut body = Vec::new();

      while !self.accept("}") {
         if self.peek().kind == TokenKind::End {
            return self.error("missing '}'");
         }

         body.push(self.statement()?);
      }

      Ok(body)
   }

   /// Reads one statement.
   pub(super) fn statement(&mut self) -> Parsed<Statement> {
      let place = self.place();
      let token = self.peek().clone();
      let is_name = token.kind == TokenKind::Name;

      if is_name && self.look(1).text == ":" && !self.language.is_keyword(&token.text) {
         self.take();
         self.take();
         return Ok(Statement {
            place,
            action: Action::Label(token.text),
         });
      }

      let mut action = None;

      if is_name {
         action = self.flow_statement(&token.text)?;

         if action.is_none() {
            action = self.basic_statement(&token.text)?;
         }

         if action.is_none() {
            action = self.scene_statement(&token.text)?;
         }

         if action.is_none() {
            action = self.goods_statement(&token.text)?;
         }

         if action.is_none() {
            action = self.game_statement()?;
         }

         if action.is_none() {
            action = self.member_statement(&token.text)?;
         }

         if action.is_none() {
            action = self.port_statement()?;
         }
      }

      match action {
         Some(action) => Ok(Statement { place, action }),
         None => self.error(format!("expected a statement, found {}", shown(&token))),
      }
   }

   /// Ends a statement.
   pub(super) fn done(&mut self, action: Action) -> Parsed<Option<Action>> {
      self.expect(";")?;
      Ok(Some(action))
   }

   /// Statements about what runs next.
   fn flow_statement(&mut self, word: &str) -> Parsed<Option<Action>> {
      match word {
         "goto" => {
            self.take();
            let label = self.name("a label")?;
            self.done(Action::Goto(label))
         }
         "call" => {
            self.take();
            self.call()
         }
         "return" => {
            self.take();
            self.done(Action::Return)
         }
         "end" => {
            self.take();
            self.done(Action::End)
         }
         "if" => {
            self.take();
            let condition = self.condition()?;
            let then = self.block()?;
            let other = if !self.accept("else") {
               None
            } else if self.is_at("if") {
               Some(vec![self.statement()?])
            } else {
               Some(self.block()?)
            };
            Ok(Some(Action::If {
               condition,
               then,
               other,
            }))
         }
         "while" => {
            self.take();
            let condition = self.condition()?;
            let body = self.block()?;
            Ok(Some(Action::While { condition, body }))
         }
         "switch" => {
            self.take();
            self.switch().map(Some)
         }
         "when" => {
            let variant = self.variant()?;
            let body = self.block()?;
            let other = if self.accept("else") {
               self.block()?
            } else {
               Vec::new()
            };
            Ok(Some(Action::When { variant, body, other }))
         }
         _ => Ok(None),
      }
   }

   fn call(&mut self) -> Parsed<Option<Action>> {
      if self.is_at("var") && self.look(1).text == "(" {
         let place = self.place();
         let selector = Operand::new(&place, Value::Variable(self.variable()?));
         self.expect("of")?;
         self.expect("[")?;
         let scripts = self.separated(|parser| parser.name("a script name"))?;
         self.expect("]")?;
         return self.done(Action::CallTable { selector, scripts });
      }

      let script = self.name("a script name")?;
      let is_loose = self.accept("loose");
      self.done(Action::Call { script, is_loose })
   }

   fn switch(&mut self) -> Parsed<Action> {
      let value = self.operand()?;
      self.expect("{")?;
      let mut cases = Vec::new();
      let mut default = None;

      while !self.accept("}") {
         let place = self.place();

         if self.accept("case") {
            let values = self.separated(Self::operand)?;
            let body = self.block()?;
            cases.push(Case { place, values, body });
         } else if self.accept("default") {
            if default.is_some() {
               return self.error("a switch has one default");
            }

            default = Some(self.block()?);
         } else {
            return self.error("expected 'case' or 'default'");
         }
      }

      Ok(Action::Switch {
         value,
         cases,
         default,
      })
   }

   /// Statements about flags, variables, messages and time.
   fn basic_statement(&mut self, word: &str) -> Parsed<Option<Action>> {
      match word {
         "set" | "clear" => {
            self.take();
            let on = word == "set";

            if self.is_at("self") {
               let letter = self.self_switch()?;
               return self.done(Action::SetSelf { letter, on });
            }

            let name = self.flag()?;
            self.done(Action::SetFlag { name, on })
         }
         "var" if self.look(1).text == "(" => self.assignment(),
         "msg" | "msgbox" => self.message(),
         "wait_button" => {
            self.take();
            self.done(Action::WaitButton)
         }
         "close_msg" => {
            self.take();
            self.done(Action::CloseMessage)
         }
         "yesno" => {
            self.take();
            let result = self.result()?;
            self.done(Action::YesNo(result))
         }
         "choice" => {
            self.take();
            self.expect("[")?;
            let options = self.separated(Self::text)?;
            self.expect("]")?;
            let cancel = if self.accept("cancel") {
               Some(self.number()?)
            } else {
               None
            };
            let result = self.result()?;
            self.done(Action::Choice {
               options,
               cancel,
               result,
            })
         }
         "delay" => {
            self.take();
            let frames = self.operand()?;
            self.done(Action::Delay(frames))
         }
         "native" => {
            self.take();
            let name = self.name("a native name")?;
            self.expect("(")?;
            let arguments = if self.is_at(")") {
               Vec::new()
            } else {
               self.separated(Self::operand)?
            };
            self.expect(")")?;
            let result = self.maybe_result()?;
            self.done(Action::Native {
               name,
               arguments,
               result,
            })
         }
         "input_number" => {
            self.take();
            let digits = self.number()?;
            let name = self.result()?;
            self.done(Action::InputNumber { digits, name })
         }
         "wait_key" => {
            self.take();
            let name = self.result()?;
            self.done(Action::WaitKey(name))
         }
         "msg_pos" => {
            self.take();
            let position = self.one_of(&MESSAGE_POSITIONS)?.index;
            self.done(Action::MessagePosition(position))
         }
         _ => Ok(None),
      }
   }

   fn assignment(&mut self) -> Parsed<Option<Action>> {
      let name = self.variable()?;

      if !self.is_one_of(&ASSIGNMENTS) {
         return self.error("expected =, +=, -=, *=, /=, %=, |= or &=");
      }

      let operator = self.take().text;

      if operator == "=" && self.accept("random") {
         self.expect("(")?;
         let bound = self.operand()?;
         self.expect(")")?;
         return self.done(Action::Random { name, bound });
      }

      let value = self.operand()?;
      self.done(Action::Assign {
         name,
         operator,
         value,
      })
   }

   fn message(&mut self) -> Parsed<Option<Action>> {
      let place = self.place();
      let is_box = self.take().text == "msgbox";
      let has_kind = is_box && self.is_one_of(&MESSAGE_BOX_KINDS) && self.is_text(1);
      let kind = has_kind.then(|| self.take().text);
      let text = self.text()?;
      let flags = if is_box { 0 } else { self.message_flags() };
      let mut result = None;

      if kind.as_deref() == Some("yesno") {
         if !self.is_at("->") {
            return self.error_at(&place, "msgbox yesno needs -> var(v)");
         }

         result = Some(self.result()?);
      }

      self.done(Action::Message {
         text,
         is_box,
         kind,
         flags,
         result,
      })
   }

   /// Reads the modifiers of a message.
   pub(super) fn message_flags(&mut self) -> i64 {
      let mut flags = 0;

      while self.peek().kind == TokenKind::Name {
         let Some((_, constant)) = MESSAGE_FLAGS.iter().find(|(word, _)| self.is_at(word)) else {
            break;
         };
         self.take();
         flags |= self.language.constant(constant);
      }

      flags
   }

   /// Reads a direction if one stands here.
   fn maybe_direction(&mut self) -> Option<u8> {
      let index = index_in(&DIRECTIONS, &self.peek().text)?;
      self.take();
      Some(index as u8)
   }

   /// Reads a transition if one stands here.
   pub(super) fn maybe_transition(&mut self) -> String {
      if self.language.words("Transition").contains(&self.peek().text) {
         self.take().text
      } else {
         DEFAULT_TRANSITION.to_string()
      }
   }

   fn color(&mut self) -> Parsed<[i64; 3]> {
      Ok([self.number()?, self.number()?, self.number()?])
   }

   /// Statements about what is seen on the map.
   fn scene_statement(&mut self, word: &str) -> Parsed<Option<Action>> {
      match word {
         "move" => {
            self.take();
            self.walk()
         }
         "face" => {
            self.take();
            let object = self.object()?;
            let mut words = DIRECTIONS.to_vec();
            words.extend(FACE_WORDS.map(|(word, _)| word));
            let direction = self.one_of(&words)?.text;
            self.done(Action::Face { object, direction })
         }
         "hide" | "show" => {
            self.take();
            let object = self.object()?;
            let on = word == "show";
            self.done(Action::Show { object, on })
         }
         "route" => {
            self.take();
            self.route().map(Some)
         }
         "wait_moves" => {
            self.take();
            let object = if self.is_at(";") {
               None
            } else {
               Some(self.object()?)
            };
            self.done(Action::WaitMoves(object))
         }
         "warp" => {
            self.take();
            self.warp()
         }
         "place" => {
            self.take();
            let object = self.object()?;
            let x = self.operand()?;
            let y = self.operand()?;
            let facing = self.maybe_direction();
            self.done(Action::Place { object, x, y, facing })
         }
         "scroll" => {
            let place = self.place();
            self.take();
            let mut words = DIRECTIONS.to_vec();
            words.push("back");
            let chosen = self.one_of(&words)?;
            let direction = (chosen.text != "back").then_some(chosen.index);
            let cells = if direction.is_none() {
               Operand::number(&place, 0)
            } else {
               self.operand()?
            };
            let mut speed = DEFAULT_SCROLL_SPEED;

            if self.is_one_of(&["speed"]) {
               self.take();
               speed = self.number()?;
            }

            self.done(Action::Scroll {
               direction,
               cells,
               speed,
            })
         }
         "tint" => {
            self.take();
            let (mut color, mut strength) = ([0; 3], 0);

            if self.is_one_of(&["off"]) {
               self.take();
            } else {
               color = self.color()?;
               strength = self.number()?;
            }

            let frames = if self.peek().kind == TokenKind::Number {
               self.number()?
            } else {
               0
            };
            self.done(Action::Tint {
               color,
               strength,
               frames,
            })
         }
         "flash" => {
            self.take();
            let color = self.color()?;
            let frames = self.number()?;
            self.done(Action::Flash { color, frames })
         }
         "shake" => {
            self.take();
            let power = self.number()?;
            let frames = self.number()?;
            self.done(Action::Shake { power, frames })
         }
         "timer" => {
            self.take();
            let starts = self.one_of(&["start", "stop"])?.text == "start";
            let action = if starts {
               Action::TimerStart(self.operand()?)
            } else {
               Action::TimerStop
            };
            self.done(action)
         }
         "encounters" => {
            self.take();

            if self.accept("roll") {
               let method = self.operand()?;
               let result = self.result()?;
               return self.done(Action::EncountersRoll { method, result });
            }

            let on = self.one_of(&["on", "off"])?.text == "on";
            self.done(Action::Encounters(on))
         }
         _ => Ok(None),
      }
   }

   fn walk(&mut self) -> Parsed<Option<Action>> {
      let object = self.object()?;
      let direction = self.one_of(&DIRECTIONS)?.index;
      let steps = if self.is_at(";") || self.is_at("checked") {
         Operand::number(&self.place(), 1)
      } else {
         self.operand()?
      };
      let is_checked = self.accept("checked");
      let result = if is_checked { self.maybe_result()? } else { None };
      self.done(Action::Move {
         object,
         direction,
         steps,
         is_checked,
         result,
      })
   }

   fn route(&mut self) -> Parsed<Action> {
      let object = self.object()?;
      let mut words = self.route_words();
      let mut movement = None;
      let mut steps = Vec::new();

      if self.peek().kind == TokenKind::Name {
         movement = Some(self.name("a movement name")?);
         words.extend(self.route_words());
         self.expect(";")?;
      } else {
         steps = self.route_steps()?;
         self.accept(";");
      }

      let has = |word: &str| words.iter().any(|known| known == word);
      Ok(Action::Route(Box::new(Route {
         object,
         steps,
         movement,
         repeats: has("repeat"),
         skips: has("skip"),
         goes_on: has("nowait") || has("repeat"),
      })))
   }

   fn route_words(&mut self) -> Vec<String> {
      let mut words = Vec::new();

      while self.is_one_of(&ROUTE_WORDS) {
         words.push(self.take().text);
      }

      words
   }

   fn warp(&mut self) -> Parsed<Option<Action>> {
      let slots = self.language.words("WarpSlot");

      if self.is_at("to") && slots.contains(&self.look(1).text) {
         self.take();
         let slot = self.kind_of("WarpSlot")?.index;
         let transition = self.maybe_transition();
         return self.done(Action::WarpTo { slot, transition });
      }

      let map = self.name("a map name")?;
      let x = self.operand()?;
      let y = self.operand()?;
      let facing = self.maybe_direction();
      let transition = self.maybe_transition();
      let goes_on = self.accept("nowait");
      self.done(Action::Warp(Box::new(Warp {
         map,
         x,
         y,
         facing,
         transition,
         goes_on,
      })))
   }

   /// Statements about items, boxes and shops, read by their first word only where the next token fits: older
   /// scripts may use the words as names.
   fn goods_statement(&mut self, word: &str) -> Parsed<Option<Action>> {
      let place = self.place();
      let next = self.look(1).text.clone();

      if let Some((kind, is_counted, needs_result)) =
         ITEM_STATEMENTS.into_iter().find(|(kind, ..)| *kind == word)
         && next == "("
      {
         self.take();
         self.expect("(")?;
         let item = self.item()?;
         let count = if is_counted && self.accept(",") {
            self.operand()?
         } else {
            Operand::number(&place, 1)
         };
         self.expect(")")?;
         let result = self.maybe_result()?;

         if result.is_none() && needs_result {
            return self.error_at(&place, format!("{kind} needs -> var(v)"));
         }

         let kind = kind.to_string();
         return self.done(Action::Item {
            kind,
            item,
            count,
            result,
         });
      }

      if BOX_STATEMENTS.contains(&word) && next == "(" {
         let kind = self.take().text;
         self.expect("(")?;
         let at = self.operand()?;
         self.expect(")")?;
         let result = self.maybe_result()?;
         return self.done(Action::BoxMove { kind, at, result });
      }

      if word == "field_effect" && self.language.words("FieldEffectOp").contains(&next) {
         self.take();
         let kind = self.kind_of("FieldEffectOp")?;
         let name = self.name("a field effect name")?;
         let amount = if kind.text == "start" {
            Some(self.operand()?)
         } else {
            None
         };
         let result = self.maybe_result()?;

         if result.is_none() && kind.text != "start" {
            return self.error_at(&place, format!("field_effect {} needs -> var(v)", kind.text));
         }

         return self.done(Action::FieldEffect {
            kind,
            name,
            amount,
            result,
         });
      }

      Ok(None)
   }

   /// An item: its name in quotes, or a value.
   pub(super) fn item(&mut self) -> Parsed<Operand> {
      if self.peek().kind != TokenKind::Text {
         return self.operand();
      }

      let place = self.place();
      Ok(Operand::new(&place, Value::Item(self.take().text)))
   }

   /// Statements about party members, vehicles and the things that only give a value.
   fn member_statement(&mut self, word: &str) -> Parsed<Option<Action>> {
      let place = self.place();

      match word {
         "transform" if self.look(1).text == "(" => {
            self.take();
            self.expect("(")?;
            let member = self.operand()?;
            self.expect(")")?;

            if !self.is_at("->") {
               return self.error_at(&place, "transform needs -> var(v)");
            }

            let result = self.result()?;
            self.done(Action::Transform { member, result })
         }
         _ if ASKING_STATEMENTS.contains(&word) && self.look(1).text == "->" => {
            let kind = self.take().text;
            let result = self.result()?;
            self.done(Action::Ask { kind, result })
         }
         "shop" if self.look(1).kind == TokenKind::Text => {
            self.take();
            let shop = self.take().text;

            if !self.accept("money") {
               let message = "shop \"Name\" money var(v); names the variable it is paid from";
               return self.error_at(&place, message);
            }

            let money = self.variable()?;
            self.done(Action::Shop { shop, money })
         }
         "role_get" | "role_set" => self.role_statement(),
         "vehicle" => {
            self.take();

            if self.peek().kind == TokenKind::Number {
               let index = self.number()?;
               return self.done(Action::Vehicle { name: None, index });
            }

            let name = Some(self.name("a vehicle class name or number")?);
            self.done(Action::Vehicle { name, index: 0 })
         }
         _ => Ok(None),
      }
   }

   /// A record role: its number, or a name.
   pub(super) fn role(&mut self) -> Parsed<RoleName> {
      if self.peek().kind == TokenKind::Number {
         return self.number().map(RoleName::Numbered);
      }

      self.name("a role name or ID").map(RoleName::Named)
   }

   fn role_statement(&mut self) -> Parsed<Option<Action>> {
      let place = self.place();
      let gets = self.take().text == "role_get";
      self.expect("(")?;
      let slot = self.operand()?;
      self.expect(",")?;
      let role = self.role()?;
      let mut rest = Vec::new();

      while self.accept(",") {
         rest.push(self.operand()?);
      }

      self.expect(")")?;
      let most = if gets { 1 } else { 2 };

      if rest.len() > most || (!gets && rest.is_empty()) {
         let message = if gets {
            "role_get takes (slot, role, element)"
         } else {
            "role_set takes (slot, role, [element,] value)"
         };
         return self.error_at(&place, message);
      }

      let value = if gets { None } else { rest.pop() };
      let element = rest.pop().unwrap_or_else(|| Operand::number(&place, 0));

      match value {
         None => {
            let bits = if self.accept("bits") {
               Some((self.number()?, self.number()?))
            } else {
               None
            };
            let result = self.result()?;
            self.done(Action::RoleGet {
               slot,
               role,
               element,
               bits,
               result,
            })
         }
         Some(value) => self.done(Action::RoleSet {
            slot,
            role,
            element,
            value,
         }),
      }
   }
}
