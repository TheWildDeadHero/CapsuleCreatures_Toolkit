//! Statements that scripts taken over from other games need. Their first words are no keywords: a word starts one
//! only where no ':' (a label) or '(' follows.

use super::super::language::{DIRECTIONS, OVERRIDE_KINDS, PORT_WORDS};
use super::super::lexer::{Token, TokenKind};
use super::super::tree::{Action, Menu, NameSource};
use super::{Parsed, Parser, shown};

/// Operands of `set_metatile`.
const METATILE_OPERANDS: usize = 4;

/// Operands of `set_metatiles <behavior> <metatile> <solid>`.
const METATILES_OPERANDS: usize = 3;

/// Operands of `flicker_metatile <x> <y> <first> <second> <times> <frames> <solid>`.
const FLICKER_OPERANDS: usize = 7;

/// The largest value of a byte: a prop's number and level, a counter's cell, a menu's numbers, a draw order.
const MAX_BYTE: i64 = 0xFF;

/// The number fields of a menu.
const MENU_NUMBERS: [&str; 5] = ["default", "columns", "rows", "delay", "cancel"];

/// The flag words of a menu, with their constants.
const MENU_FLAGS: [(&str, &str); 2] = [("fadewait", "kMenuFadeWait"), ("wide", "kMenuWidthAll")];

impl Parser<'_> {
   /// Reads the statement of a script port that starts here; nothing for another statement.
   pub(super) fn port_statement(&mut self) -> Parsed<Option<Action>> {
      let word = self.peek().text.clone();

      if !PORT_WORDS.contains(&word.as_str()) || matches!(self.look(1).text.as_str(), ":" | "(") {
         return Ok(None);
      }

      self.take();
      let action = match word.as_str() {
         "lock" => Action::Lock(self.is_all()),
         "release" => Action::Release(self.is_all()),
         "wait_msg" => Action::WaitMessage,
         "wait_state" => Action::WaitState,
         "remove" => Action::Remove(self.object()?),
         "visible" => {
            let object = self.object()?;
            let on = self.one_of(&["on", "off"])?.text == "on";
            Action::Visible { object, on }
         }
         "set_template" => {
            let object = self.object()?;
            let kind = self.kind_of("TemplateOp")?;
            let count = match kind.text.as_str() {
               "pos" => 2,
               "movement" => 1,
               _ => 0,
            };
            Action::SetTemplate {
               object,
               kind: kind.index,
               operands: self.operands(count)?,
            }
         }
         "door" => {
            let kind = self.kind_of("DoorOp")?;
            let count = if kind.text == "wait" { 0 } else { 2 };
            let operands = self.operands(count)?;
            Action::Door { kind, operands }
         }
         "weather" => {
            let kind = self.kind_of("WeatherOp")?;
            let value = if kind.text == "set" {
               Some(self.operand()?)
            } else {
               None
            };
            Action::Weather { kind, value }
         }
         "fade" => self.fade()?,
         "set_metatile" => self.plain("SetMetatile", METATILE_OPERANDS)?,
         "set_metatiles" => self.plain("SetMetatiles", METATILES_OPERANDS)?,
         "flicker_metatile" => self.plain("FlickerMetatile", FLICKER_OPERANDS)?,
         "respawn" => self.plain("Respawn", 1)?,
         "prop" => self.prop()?,
         "counter" => self.counter()?,
         "stat" => self.stat()?,
         "name" => self.name_slot()?,
         "menu" => return self.menu().map(Some),
         "order" => self.order()?,
         "override" => {
            let kind = self.one_of(&OVERRIDE_KINDS)?;
            let set = self.name("an override set's name")?;
            Action::Override { kind, set }
         }
         "set_warp" => {
            let slot = self.kind_of("WarpSlot")?.index;
            let map = self.name("a map name")?;
            let x = self.operand()?;
            let y = self.operand()?;
            Action::SetWarp { slot, map, x, y }
         }
         "sound" => {
            let kind = self.kind_of("SoundOp")?;
            let mut operands = Vec::new();

            for _ in 0..self.language.sound_operands(&kind.text) {
               if !self.is_at(";") {
                  operands.push(self.operand()?);
               }
            }

            Action::Sound { kind, operands }
         }
         "wait_sound" => Action::WaitSound(self.kind_of("SoundWait")?),
         _ => {
            let name = self.name("a mart name")?;
            let kind = if self.peek().kind == TokenKind::Number {
               self.number()?
            } else {
               0
            };
            Action::Mart { name, kind }
         }
      };
      self.done(action)
   }

   /// Takes `all` where it stands.
   fn is_all(&mut self) -> bool {
      self.accept("all")
   }

   fn plain(&mut self, opcode: &'static str, count: usize) -> Parsed<Action> {
      let operands = self.operands(count)?;
      Ok(Action::Plain { opcode, operands })
   }

   fn fade(&mut self) -> Parsed<Action> {
      let kind = self.kind_of("FadeOp")?;
      let (mut speed, mut swaps) = (0, false);

      while self.is_one_of(&["speed", "swap"]) {
         if self.take().text == "speed" {
            speed = self.number()?;
         } else {
            swaps = true;
         }
      }

      Ok(Action::Fade { kind, speed, swaps })
   }

   /// A number of one byte; `complain` words the message from how the source writes a wrong one.
   fn byte(&mut self, most: i64, complain: impl Fn(&str) -> String) -> Parsed<i64> {
      let (value, written) = self.written_number()?;

      if (0..=most).contains(&value) {
         Ok(value)
      } else {
         self.error(complain(&written))
      }
   }

   /// Two cells, each up to `most`.
   fn cells(&mut self, most: i64, complain: impl Fn(&str) -> String) -> Parsed<(i64, i64)> {
      let (x, written_x) = self.written_number()?;
      let (y, written_y) = self.written_number()?;

      if (0..=most).contains(&x) && (0..=most).contains(&y) {
         return Ok((x, y));
      }

      self.error(complain(&format!("{written_x} {written_y}")))
   }

   /// Takes an asset of a kind; `complain` begins the message for anything else.
   fn asset(&mut self, name_space: &str, complain: &str) -> Parsed<String> {
      let token = self.take();
      let is_right = token.kind == TokenKind::Reference
         && token
            .text
            .strip_prefix(name_space)
            .is_some_and(|rest| rest.starts_with(':'));

      if is_right {
         Ok(token.text)
      } else {
         self.unexpected(complain, &token)
      }
   }

   /// The error "COMPLAINT, found TOKEN" at the token after it.
   fn unexpected<T>(&self, complain: &str, token: &Token) -> Parsed<T> {
      self.error(format!("{complain}, found {}", shown(token)))
   }

   fn prop(&mut self) -> Parsed<Action> {
      let kind = self.kind_of("PropOp")?;
      let id = self.byte(MAX_BYTE, |found| {
         format!("prop: its number must be 0-{MAX_BYTE}, not {found}")
      })?;

      match kind.text.as_str() {
         "place" => {
            let sprite = self.asset("sprite", "prop place: expected a sprite:NAME")?;
            let x = self.operand()?;
            let y = self.operand()?;
            let level = self.byte(MAX_BYTE, |found| {
               format!("prop place: its level must be 0-{MAX_BYTE}, not {found}")
            })?;
            let facing = self.one_of(&DIRECTIONS)?.index;
            Ok(Action::PropPlace {
               id,
               sprite,
               x,
               y,
               level,
               facing,
            })
         }
         "face" => {
            let facing = self.one_of(&DIRECTIONS)?.index;
            Ok(Action::PropFace { id, facing })
         }
         _ => Ok(Action::PropRemove(id)),
      }
   }

   fn counter(&mut self) -> Parsed<Action> {
      let kind = self.kind_of("CounterOp")?;
      let name = self.name("a counter box's name")?;
      let mut at = None;

      if kind.text == "show" {
         self.expect("at")?;
         at = Some(self.cells(MAX_BYTE, |found| {
            format!("counter show: cells 0-{MAX_BYTE}, not {found}")
         })?);
      }

      Ok(Action::Counter { kind, name, at })
   }

   fn stat(&mut self) -> Parsed<Action> {
      if self.accept("get") {
         let token = self.take();

         if token.kind != TokenKind::Name {
            return self.unexpected("stat get: expected a game statistic's name", &token);
         }

         let (name, result) = (token.text, self.result()?);
         return Ok(Action::StatGet { name, result });
      }

      self.expect("add")?;
      // A keyword may name a stat too (`steps`).
      let token = self.take();

      if token.kind != TokenKind::Name {
         return self.unexpected("stat add: expected a game statistic's name", &token);
      }

      let amount = if self.is_at(";") {
         None
      } else {
         Some(self.operand()?)
      };
      let name = token.text;
      Ok(Action::Stat { name, amount })
   }

   fn name_slot(&mut self) -> Parsed<Action> {
      let slot = self.take();

      if !matches!(slot.kind, TokenKind::Reference | TokenKind::Name) {
         return self.unexpected("name: expected a name placeholder", &slot);
      }

      self.expect("=")?;
      let source = Box::new(self.name_source()?);
      let slot = slot.text;
      Ok(Action::Name { slot, source })
   }

   fn name_source(&mut self) -> Parsed<NameSource> {
      if self.is_text(0) {
         return self.text().map(NameSource::Text);
      }

      if self.peek().kind == TokenKind::Reference && self.peek().text.starts_with("list:") {
         let list = self.take().text;
         return Ok(NameSource::List(list, self.operand()?));
      }

      if self.accept("number") {
         return self.operand().map(NameSource::Number);
      }

      // A keyword may be a kind too (`move`).
      let kind = self.take();

      if kind.kind != TokenKind::Name {
         let message = "name: expected a name kind, number, text:KEY or list:NAME";
         return self.unexpected(message, &kind);
      }

      let id = self.operand()?;
      let count = if self.accept("count") {
         Some(self.operand()?)
      } else {
         None
      };
      Ok(NameSource::Kind(kind.text, id, count))
   }

   fn order(&mut self) -> Parsed<Action> {
      let object = self.object()?;
      let order = if self.accept("reset") {
         None
      } else {
         Some(self.byte(MAX_BYTE, |found| {
            format!("order: the order must be 0-{MAX_BYTE} or reset, not {found}")
         })?)
      };
      Ok(Action::Order { object, order })
   }

   fn menu(&mut self) -> Parsed<Action> {
      let own_delay = self.language.constant("kMenuStyleDelay");
      let anchor_end = self.language.constant("kMenuAnchorEnd");
      let mut menu = Menu {
         list: self.asset("list", "menu: expected a list:NAME")?,
         style: None,
         result: String::new(),
         at: None,
         cursor: 0,
         columns: 1,
         rows: 0,
         delay: own_delay,
         cancel: None,
         flags: 0,
         has_back: true,
         shown: None,
      };

      while !self.is_at("->") {
         self.menu_field(&mut menu, own_delay - 1, anchor_end)?;
      }

      menu.result = self.result()?;
      self.expect(";")?;

      if menu.columns < 1 {
         return self.error("menu: columns must be 1 or more");
      }

      if menu.flags & anchor_end != 0 && menu.at.is_none() {
         return self.error("menu: anchor end needs at x y (the bottom-right cell)");
      }

      Ok(Action::Menu(Box::new(menu)))
   }

   fn menu_field(&mut self, menu: &mut Menu, most_delay: i64, anchor_end: i64) -> Parsed<()> {
      if self.accept("at") {
         let most = MAX_BYTE - 1;
         menu.at = Some(self.cells(most, |found| {
            format!("menu: at needs cells 0-{most}, not {found}")
         })?);
      } else if let Some(word) = MENU_NUMBERS.into_iter().find(|word| self.accept(word)) {
         let most = if word == "delay" { most_delay } else { MAX_BYTE };
         let value = self.byte(most, |found| {
            format!("menu: {word} must be 0-{most}, not {found}")
         })?;

         match word {
            "default" => menu.cursor = value,
            "columns" => menu.columns = value,
            "rows" => menu.rows = value,
            "delay" => menu.delay = value,
            _ => menu.cancel = Some(value),
         }
      } else if let Some((_, constant)) = MENU_FLAGS.into_iter().find(|(word, _)| self.accept(word)) {
         menu.flags |= self.language.constant(constant);
      } else if self.accept("noback") {
         menu.has_back = false;
      } else if self.accept("show") {
         menu.shown = Some(self.operand()?);
      } else if self.accept("anchor") {
         self.expect("end")?;
         menu.flags |= anchor_end;
      } else if self.accept("style") {
         menu.style = Some(self.asset("text_box", "menu: style needs a text_box:NAME")?);
      } else {
         let found = shown(self.peek());
         return self.error(format!("menu: unknown field {found}"));
      }

      Ok(())
   }
}
