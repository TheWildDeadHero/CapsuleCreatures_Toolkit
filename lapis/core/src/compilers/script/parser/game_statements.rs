//! Statements about the game's systems: the party, battles, clocks, contacts and more. Their first words are no
//! keywords (a script may still name a label or a variable so), so each is read only where the next tokens fit.

use super::super::language::{CONTACT_METHOD_KINDS, LEVEL_WORDS, NURSERY_IN_WORD, NURSERY_WAITING, Word};
use super::super::lexer::{Token, TokenKind};
use super::super::tree::{Action, EncounterSetup, Operand, Value};
use super::statements::DEFAULT_TRANSITION;
use super::{Parsed, Parser};
use crate::json::repr_text;

/// Tokens of a `var(NAME)` operand.
const VARIABLE_TOKENS: usize = 4;

/// Operands of `camera shake`.
const SHAKE_OPERANDS: usize = 4;

/// Operands of `picture show`.
const PICTURE_OPERANDS: usize = 3;

/// The plot kinds that give no value.
const SILENT_PLOT_KINDS: [&str; 4] = ["plant", "water", "clear", "visit"];

/// The nursery kinds with an operand.
const NURSERY_OPERAND: [&str; 5] = ["deposit", "withdraw", "levels", "fee", "name"];

/// The contact kinds with operands after the name, and how many.
const CONTACT_OPERANDS: [(&str, usize); 10] = [
   ("add", 1),
   ("meet", 2),
   ("drop", 1),
   ("species", 1),
   ("calls", 1),
   ("role", 1),
   ("status", 1),
   ("odds", 1),
   ("fee", 1),
   ("call", 1),
];

/// The combine kinds that may name a result.
const COMBINE_CHOOSING: [&str; 3] = ["run", "fee", "option"];

/// The dex kinds that read the bestiary, and how many of its names or numbers they take.
const DEX_BESTIARY_KINDS: [(&str, usize); 5] = [
   ("param", 2),
   ("area", 2),
   ("number", 2),
   ("tier", 3),
   ("shown", 2),
];

/// The sides an encounter is set for, with their constants.
const ENCOUNTER_SIDES: [(&str, &str); 4] = [
   ("a", "kEncounterSideA"),
   ("b", "kEncounterSideB"),
   ("c", "kEncounterSideC"),
   ("current", "kEncounterSideCurrent"),
];

/// The texts of a side, with their constants, in the order of their bits.
pub(in super::super) const ENCOUNTER_TEXTS: [(&str, &str); 3] = [
   ("intro", "kEncounterHasIntro"),
   ("defeat", "kEncounterHasDefeat"),
   ("cannot", "kEncounterHasCannot"),
];

/// The modifiers of an encounter, with their constants.
const ENCOUNTER_BITS: [(&str, &str); 3] = [
   ("pair", "kEncounterPair"),
   ("rematch", "kEncounterRematch"),
   ("no_music", "kEncounterNoMusic"),
];

/// The first words of a pair list.
fn first_words<const N: usize>(pairs: &[(&'static str, &str); N]) -> [&'static str; N] {
   pairs.map(|(word, _)| word)
}

/// The constant beside a word.
fn beside<'a>(pairs: &[(&str, &'a str)], word: &str) -> Option<&'a str> {
   pairs
      .iter()
      .find(|(known, _)| *known == word)
      .map(|(_, constant)| *constant)
}

impl Parser<'_> {
   /// Reads the statement of a game system that starts here; nothing for another statement.
   pub(super) fn game_statement(&mut self) -> Parsed<Option<Action>> {
      let word = self.peek().text.clone();
      let next = self.look(1).clone();
      let language = self.language;
      let takes = |kinds: &str| language.words(kinds).contains(&next.text);
      let starts = |kinds: &str| {
         let kinds = language.words(kinds).iter();
         kinds.map(|kind| first_part(kind)).any(|first| first == next.text)
      };

      match word.as_str() {
         "darkness" if self.is_single_operand(&next) => self.darkness(),
         "map" if takes("MapViewOp") => {
            self.take();
            let kind = self.kind_of("MapViewOp")?;
            let count = usize::from(kind.text == "layout");
            self.scene("map", Some(kind), count)
         }
         "animation" if takes("AnimationOp") => {
            self.take();
            let kind = self.kind_of("AnimationOp")?;
            let count = if kind.text == "arg" { 2 } else { 1 };
            self.scene("animation", Some(kind), count)
         }
         "camera" if takes("CameraOp") => self.camera(),
         "clock" if takes("ClockOp") => self.clock(),
         "dex" if starts("DexOp") => self.dex(),
         "save" if next.text == "->" => {
            self.take();
            let result = self.result()?;
            self.done(Action::Save(result))
         }
         "boxes" if starts("BoxesOp") => self.boxes(),
         "plot" if self.is_plot(&next) => self.plot(),
         "picture" if takes("PictureOp") => {
            self.take();
            let kind = self.kind_of("PictureOp")?;
            let count = if kind.text == "show" { PICTURE_OPERANDS } else { 0 };
            self.scene("picture", Some(kind), count)
         }
         "screen" if self.is_single_operand(&next) => {
            self.take();
            self.scene("screen", None, 1)
         }
         "flight" if takes("FlightOp") => self.flight(),
         "escape" if next.text == ";" || next.text == "->" || takes("Transition") => {
            self.take();
            let transition = self.maybe_transition();
            let result = self.maybe_result()?;
            self.done(Action::Escape { transition, result })
         }
         "field_action" if takes("FieldActionOp") => {
            let place = self.place();
            self.take();
            let kind = self.kind_of("FieldActionOp")?;
            let name = self.name("a field action name")?;

            if !self.is_at("->") {
               return self.error_at(&place, format!("field_action {} needs -> var(v)", kind.text));
            }

            let result = self.result()?;
            self.done(Action::FieldAction { kind, name, result })
         }
         "encounter" if takes("EncounterOp") => self.encounter(),
         "party" if starts("PartyOp") => self.party(),
         "member" if self.is_member(&next) => self.member(),
         "battle" => self.battle(&next),
         "nursery" if takes("NurseryOp") => self.nursery(),
         "contact" if takes("ContactOp") => self.contact(),
         "combine" if takes("CombineOp") => self.combine(),
         _ => Ok(None),
      }
   }

   /// Whether the token after a statement's word starts its only operand: a number, `var` or a name before ';'.
   fn is_single_operand(&self, next: &Token) -> bool {
      next.kind == TokenKind::Number
         || next.text == "var"
         || (next.kind == TokenKind::Name && self.look(2).text == ";")
   }

   fn is_member(&self, next: &Token) -> bool {
      let is_field = || self.language.words("MemberField").contains(&self.look(2).text);
      next.kind == TokenKind::Number || next.text == "var" || (next.kind == TokenKind::Name && is_field())
   }

   fn is_plot(&self, next: &Token) -> bool {
      if next.text == "at" {
         return true;
      }

      let kind = &self
         .look(1 + if next.text == "var" { VARIABLE_TOKENS } else { 1 })
         .text;
      kind != "at" && self.language.words("PlotOp").contains(kind)
   }

   /// A kind made of two words, as the VM names it.
   fn two_words(&self, kinds: &str, text: &str) -> Option<Word> {
      let index = self.language.index(kinds, text)?;
      let text = text.to_string();
      Some(Word { index, text })
   }

   fn darkness(&mut self) -> Parsed<Option<Action>> {
      self.sets_darkness = true;
      self.take();
      let level = self.operand()?;
      let fades = self.accept("fade");
      self.done(Action::Darkness { level, fades })
   }

   fn scene(&mut self, word: &'static str, kind: Option<Word>, count: usize) -> Parsed<Option<Action>> {
      let operands = self.operands(count)?;
      self.done(Action::Scene { word, kind, operands })
   }

   fn camera(&mut self) -> Parsed<Option<Action>> {
      self.take();
      let mut kind = self.kind_of("CameraOp")?;
      let mut operands = Vec::new();

      if kind.text == "shake" {
         operands = self.operands(SHAKE_OPERANDS)?;

         if self.accept("silent")
            && let Some(silent) = self.two_words("CameraOp", "shake silent")
         {
            kind = silent;
         }
      }

      let word = "camera";
      let kind = Some(kind);
      self.done(Action::Scene { word, kind, operands })
   }

   fn clock(&mut self) -> Parsed<Option<Action>> {
      self.take();
      let kind = self.kind_of("ClockOp")?;
      let hours = if kind.text == "wait" {
         Some(self.operand()?)
      } else {
         None
      };
      let has_result = kind.text != "reset" && (kind.text != "events" || self.is_at("->"));
      let result = if has_result { Some(self.result()?) } else { None };
      self.done(Action::Clock { kind, hours, result })
   }

   fn plot(&mut self) -> Parsed<Option<Action>> {
      self.take();

      if self.look(0).text == "at" {
         let kind = self.kind_of("PlotOp")?;
         let plot = self.object()?;
         let result = Some(self.result()?);
         return self.done(Action::Plot {
            kind,
            plot,
            crop: None,
            result,
         });
      }

      let plot = self.operand()?;
      let kind = self.kind_of("PlotOp")?;
      let crop = if kind.text == "plant" {
         Some(self.operand()?)
      } else {
         None
      };
      let answers = !SILENT_PLOT_KINDS.contains(&kind.text.as_str());
      let result = if answers { Some(self.result()?) } else { None };
      self.done(Action::Plot {
         kind,
         plot,
         crop,
         result,
      })
   }

   fn flight(&mut self) -> Parsed<Option<Action>> {
      let place = self.place();
      self.take();
      let kind = self.kind_of("FlightOp")?;
      let mut transition = DEFAULT_TRANSITION.to_string();

      if kind.text == "menu" {
         if !self.is_at("->") {
            return self.error_at(&place, "flight menu needs -> var(v)");
         }

         let result = Some(self.result()?);
         return self.done(Action::Flight {
            kind,
            point: None,
            transition,
            result,
         });
      }

      let point = Some(self.name("a flight point name")?);

      if kind.text == "visit" {
         transition = self.maybe_transition();
      }

      self.done(Action::Flight {
         kind,
         point,
         transition,
         result: None,
      })
   }

   fn member(&mut self) -> Parsed<Option<Action>> {
      self.take();
      let slot = self.operand()?;
      let place = self.place();
      let fields = self.language.words("MemberField");

      if !fields.contains(&self.peek().text) {
         let found = repr_text(&self.peek().text);
         return self.error_at(
            &place,
            format!("member reads {}, found {found}", fields.join(", ")),
         );
      }

      let field = self.kind_of("MemberField")?;
      let data = if field.text == "data" {
         Some(self.operand()?)
      } else {
         None
      };
      let result = self.result()?;
      self.done(Action::Member {
         slot,
         field,
         data,
         result,
      })
   }

   fn boxes(&mut self) -> Parsed<Option<Action>> {
      let place = self.place();
      self.take();
      let mut kind = self.take().text;
      let mut sought = None;

      if kind == "find" {
         self.expect("move")?;
         kind = "find move".to_string();
         sought = Some(self.operand()?);
      }

      let Some(kind) = self.two_words("BoxesOp", &kind) else {
         return self.error_at(&place, format!("boxes takes no {kind}"));
      };
      let result = self.result()?;
      self.done(Action::Boxes { kind, sought, result })
   }

   fn party(&mut self) -> Parsed<Option<Action>> {
      let place = self.place();
      self.take();
      let mut kind = self.take().text;
      let mut only_hatched = false;
      let mut operands = Vec::new();
      let mut species = None;

      if kind == "count" && self.accept("alive") {
         kind = "count alive".to_string();
      } else if kind == "has" {
         self.expect("type")?;
         kind = "has type".to_string();
      } else if !self.language.words("PartyOp").contains(&kind) {
         let kinds = self.language.words("PartyOp").join(", ");
         return self.error_at(&place, format!("party takes {kinds}, found {}", repr_text(&kind)));
      }

      match kind.as_str() {
         "count" => only_hatched = self.accept("hatched"),
         "count alive" => operands.push(if self.accept("except") {
            self.operand()?
         } else {
            Operand::number(&place, self.language.constant("kNoMember"))
         }),
         "has type" => operands.push(self.operand()?),
         "find" if self.accept("species") => {
            kind = "find species".to_string();
            operands.push(self.operand()?);
         }
         "find" => {
            self.expect("move")?;
            operands.push(self.operand()?);
         }
         "give" if self.accept("egg") => {
            kind = "give egg".to_string();
            operands.push(self.operand()?);
         }
         "give" => {
            operands = self.operands(2)?;
            operands.push(if self.accept("item") {
               self.operand()?
            } else {
               Operand::number(&place, 0)
            });
         }
         // The member and the move's slot.
         "forget" => operands = self.operands(2)?,
         _ => {}
      }

      let mut result = None;

      if !matches!(kind.as_str(), "heal" | "stash" | "restore" | "forget") {
         result = Some(self.result()?);

         if kind == "find" && self.accept("species") {
            species = Some(self.variable()?);
         }
      }

      let Some(kind) = self.two_words("PartyOp", &kind) else {
         return self.error_at(&place, format!("party takes no {kind}"));
      };
      self.done(Action::Party {
         kind,
         only_hatched,
         result,
         species,
         operands,
      })
   }

   fn battle(&mut self, next: &Token) -> Parsed<Option<Action>> {
      let asks_rematch = next.text == "rematch" && matches!(self.look(2).text.as_str(), "due" | "ready");

      if asks_rematch || next.text == "prepare" || next.text == "outcome" {
         return self.battle_setup();
      }

      if !self.language.words("BattleKind").contains(&next.text) {
         return Ok(None);
      }

      let place = self.place();
      self.take();
      let kind = self.kind_of("BattleKind")?;
      let mut operands = Vec::new();

      match kind.text.as_str() {
         "unowned" => {
            operands = self.operands(2)?;
            let has_item = !self.is_at("->") && !self.is_at(";");
            operands.push(if has_item {
               self.operand()?
            } else {
               Operand::number(&place, 0)
            });
         }
         "scripted" => operands.push(self.operand()?),
         _ => {}
      }

      let result = self.maybe_result()?;
      self.done(Action::Battle {
         kind,
         operands,
         result,
      })
   }

   fn battle_setup(&mut self) -> Parsed<Option<Action>> {
      let place = self.place();
      self.take();
      let mut kind = self.take().text;

      if kind == "rematch" {
         kind = format!("rematch {}", self.take().text);
      }

      let mut operands = Vec::new();
      let mut result = None;
      let mut flags = 0;

      if kind == "prepare" {
         operands = self.operands(2)?;
         operands.push(if self.accept("item") {
            self.operand()?
         } else {
            Operand::number(&place, 0)
         });

         if self.accept("event") {
            flags = self.language.constant("kPrepareEvent");
         }
      } else {
         result = Some(self.result()?);
      }

      let Some(kind) = self.two_words("BattleSetupOp", &kind) else {
         return self.error_at(&place, format!("battle takes no {kind}"));
      };
      self.done(Action::BattleSetup {
         kind,
         operands,
         flags,
         result,
      })
   }

   fn nursery(&mut self) -> Parsed<Option<Action>> {
      let place = self.place();
      self.take();
      let kind = self.kind_of("NurseryOp")?;
      let word = kind.text.as_str();
      let operand = if NURSERY_OPERAND.contains(&word) {
         Some(self.operand()?)
      } else {
         None
      };
      let names_one = !NURSERY_WAITING.contains(&word) && self.accept(NURSERY_IN_WORD);
      let nursery = if names_one {
         Some(self.name("a nursery name")?)
      } else {
         None
      };
      let pays = word == "withdraw" && self.accept("pay");
      let money = if pays { Some(self.variable()?) } else { None };

      if !self.is_at("->") {
         return self.error_at(&place, format!("nursery {word} needs -> var(v)"));
      }

      let result = self.result()?;
      self.done(Action::Nursery {
         kind,
         operand,
         nursery,
         money,
         result,
      })
   }

   fn contact(&mut self) -> Parsed<Option<Action>> {
      let place = self.place();
      self.take();
      let kind = self.kind_of("ContactOp")?;
      let word = kind.text.as_str();
      let is_method = CONTACT_METHOD_KINDS.contains(&word);
      let name = self.name(if is_method {
         "a call method name"
      } else {
         "a contact list name"
      })?;
      let count = CONTACT_OPERANDS.iter().find(|(known, _)| *known == word);
      let operands = self.operands(count.map_or(0, |(_, count)| *count))?;
      let role = if word == "role" { Some(self.role()?) } else { None };
      let pays = word == "call" && self.accept("pay");
      let money = if pays { Some(self.variable()?) } else { None };

      if !self.is_at("->") {
         return self.error_at(&place, format!("contact {word} needs -> var(v)"));
      }

      let result = self.result()?;
      self.done(Action::Contact {
         kind,
         name,
         operands,
         role,
         money,
         result,
      })
   }

   fn combine(&mut self) -> Parsed<Option<Action>> {
      let place = self.place();
      self.take();
      let kind = self.kind_of("CombineOp")?;
      let word = kind.text.as_str();
      let name = self.name("a combination method name")?;
      let mut members = Vec::new();
      let mut chosen = None;

      if word != "open" {
         self.expect("(")?;
         members = self.separated(Self::combine_input)?;
         self.expect(")")?;

         if COMBINE_CHOOSING.contains(&word) && self.accept("at") {
            chosen = Some(self.operand()?);
         } else if word == "option" {
            let message = "combine option needs at <n> (which of its results, from 1)";
            return self.error_at(&place, message);
         }
      }

      if !self.is_at("->") {
         return self.error_at(&place, format!("combine {word} needs -> var(v)"));
      }

      let result = self.result()?;
      self.done(Action::Combine {
         kind,
         name,
         members,
         chosen,
         result,
      })
   }

   /// An input of a combination: a party member, a storage slot (`box N`) or an item.
   fn combine_input(&mut self) -> Parsed<Operand> {
      if self.is_at("box") && !matches!(self.look(1).text.as_str(), "," | ")") {
         let place = self.place();
         self.take();
         let slot = Box::new(self.operand()?);
         return Ok(Operand::new(&place, Value::BoxSlot(slot)));
      }

      self.item()
   }

   fn encounter(&mut self) -> Parsed<Option<Action>> {
      let place = self.place();
      self.take();
      let kind = self.kind_of("EncounterOp")?;

      let action = match kind.text.as_str() {
         "set" => self.encounter_setup()?,
         "select" => {
            let place = self.place();
            let sides = &ENCOUNTER_SIDES[..ENCOUNTER_SIDES.len() - 1];
            Action::EncounterSelect(match beside(sides, &self.peek().text) {
               Some(constant) => {
                  self.take();
                  Operand::number(&place, self.language.constant(constant))
               }
               None => self.operand()?,
            })
         }
         "get" => {
            let field = self.kind_of("EncounterField")?;

            if !self.is_at("->") {
               let message = format!("encounter get {} needs -> var(v)", field.text);
               return self.error_at(&place, message);
            }

            Action::EncounterGet {
               field: field.index,
               result: self.result()?,
            }
         }
         "text" => {
            let word = self.one_of(&first_words(&ENCOUNTER_TEXTS))?;
            let constant = ENCOUNTER_TEXTS[usize::from(word.index)].1;
            Action::EncounterText {
               which: self.language.constant(constant),
               flags: self.message_flags(),
            }
         }
         "next" => Action::EncounterNext(self.maybe_result()?),
         _ => Action::Encounter(kind),
      };
      self.done(action)
   }

   fn encounter_setup(&mut self) -> Parsed<Action> {
      let side = self.one_of(&first_words(&ENCOUNTER_SIDES))?;
      let mut setup = EncounterSetup {
         side: self.language.constant(ENCOUNTER_SIDES[usize::from(side.index)].1),
         party: self.operand()?,
         object: self.object()?,
         beaten: None,
         texts: Vec::new(),
         after: None,
         then: None,
         bits: 0,
         mode: 0,
      };

      while !self.is_at(";") {
         let word = self.peek().text.clone();

         if self.accept("beaten") {
            setup.beaten = Some(self.flag()?);
         } else if beside(&ENCOUNTER_TEXTS, &word).is_some() {
            self.take();
            let text = self.text()?;
            setup.texts.retain(|(known, _)| *known != word);
            setup.texts.push((word, text));
         } else if self.accept("after") {
            setup.after = Some(self.name("a script name")?);
         } else if self.accept("then") {
            setup.then = Some(self.name("a script name")?);
         } else if self.accept("mode") {
            setup.mode = self.number()?;
         } else if let Some(constant) = beside(&ENCOUNTER_BITS, &word) {
            self.take();
            setup.bits |= self.language.constant(constant);
         } else {
            let texts = first_words(&ENCOUNTER_TEXTS).join(", ");
            let bits = first_words(&ENCOUNTER_BITS).join(", ");
            let found = repr_text(&word);
            return self.error(format!(
               "encounter set: expected beaten, {texts}, after, then, mode, {bits}, found {found}"
            ));
         }
      }

      Ok(Action::EncounterSet(Box::new(setup)))
   }

   fn dex(&mut self) -> Parsed<Option<Action>> {
      self.take();
      let first = self.take().text;
      let mut kind = first.clone();
      let mut species = None;
      let mut is_regional = false;
      let mut operands = Vec::new();

      if let Some((_, count)) = DEX_BESTIARY_KINDS.iter().find(|(known, _)| *known == first) {
         operands = (0..*count)
            .map(|_| self.dex_operand())
            .collect::<Parsed<Vec<_>>>()?;
      } else if first == "held" {
         let part = self.dex_part("held", &["item", "chance"], " or ")?;
         kind = format!("held {part}");
         operands = vec![self.dex_operand()?, self.operand()?];
      } else if first == "raise" {
         return self.dex_raise();
      } else if first == "in" {
         let part = self.dex_part("in", &LEVEL_WORDS, ", ")?;
         kind = format!("in {part}");
         operands = vec![self.dex_operand()?, self.operand()?];
      } else if first == "research" {
         let part = self.dex_part("research", &["points", "level"], " or ")?;
         kind = format!("research {part}");
         operands = vec![self.dex_operand()?];
      } else if matches!(first.as_str(), "seen" | "caught") && self.accept("species") {
         kind = format!("{first} species");
         species = Some(self.operand()?);
      } else if first == "enable" {
         self.expect("national")?;
         kind = "enable national".to_string();
      } else if matches!(first.as_str(), "seen" | "caught" | "complete") {
         is_regional = self.accept("regional");
      }

      let Some(kind) = self.two_words("DexOp", &kind) else {
         return self.error(format!("dex: unknown kind {}", repr_text(&kind)));
      };
      let result = if first == "enable" {
         None
      } else {
         Some(self.result()?)
      };
      self.done(Action::Dex {
         kind,
         is_regional,
         species,
         result,
         operands,
      })
   }

   /// The second word of a dex kind. A wrong one is reported at the token after it.
   fn dex_part(&mut self, first: &str, parts: &[&str], between: &str) -> Parsed<String> {
      let part = self.take().text;

      if parts.contains(&part.as_str()) {
         return Ok(part);
      }

      let known = parts.join(between);
      self.error(format!("dex {first}: {known}, got {}", repr_text(&part)))
   }

   /// `dex raise ENTRY PARAMETER [AMOUNT] [-> var(v)];`
   fn dex_raise(&mut self) -> Parsed<Option<Action>> {
      let place = self.place();
      let mut operands = vec![self.dex_operand()?, self.dex_operand()?];
      let has_amount = !self.is_at("->") && !self.is_at(";");
      operands.push(if has_amount {
         self.operand()?
      } else {
         Operand::number(&place, 1)
      });
      let result = self.maybe_result()?;
      let Some(kind) = self.two_words("DexOp", "raise") else {
         return self.error("dex: unknown kind 'raise'");
      };
      self.done(Action::Dex {
         kind,
         is_regional: false,
         species: None,
         result,
         operands,
      })
   }

   /// A name of the bestiary in quotes, or a value.
   fn dex_operand(&mut self) -> Parsed<Operand> {
      if self.peek().kind != TokenKind::Text {
         return self.operand();
      }

      let place = self.place();
      Ok(Operand::new(&place, Value::Bestiary(self.take().text)))
   }
}

/// The first word of a kind.
fn first_part(kind: &str) -> &str {
   kind.split(' ').next().unwrap_or(kind)
}
