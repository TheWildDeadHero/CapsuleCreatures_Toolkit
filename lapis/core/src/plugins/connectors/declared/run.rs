//! Runs a connector's register(c) on declarations.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;

use super::super::attach::{point, point_names};
use super::fields::{Given, Run, Stop, field};
use super::lines::{Line, Word, lines_of};
use super::syntax::{Argument, Expression, Parser};
use super::values::{Function, Names, Value, combined};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// Steps a connector may take: what needs more is no list of declarations.
const MOST_STEPS: usize = 200_000;

/// Functions that may be inside each other.
const MOST_DEPTH: usize = 40;

/// The function every connector has.
const REGISTER: &str = "register";

/// The file of a package.
const PACKAGE_FILE: &str = "__init__.py";

/// What a connector declares.
#[derive(Clone, Debug, Default)]
pub struct Declared {
   /// The blocks' descriptions by attach point.
   pub points: IndexMap<String, Json>,
   /// How many steps it adds after references are resolved.
   pub resolves: usize,
   /// How many checks of its own it has.
   pub validates: usize,
}

/// A connector while its register(c) runs.
struct Connector<'a> {
   plugin: &'a str,
   modules: RefCell<HashMap<PathBuf, Rc<RefCell<Names>>>>,
   declared: RefCell<Declared>,
   steps: Cell<usize>,
   depth: Cell<usize>,
}

/// How a line went on.
enum Flow {
   Next,
   Return(Value),
}

fn read_words<'a, T>(words: &'a [Word], read: impl FnOnce(&mut Parser<'a>) -> Option<T>) -> Run<T> {
   let mut parser = Parser::new(words);
   let found = read(&mut parser).ok_or(Stop::Unread)?;
   parser.is_at_end().then_some(found).ok_or(Stop::Unread)
}

/// The words before and after a sign outside every bracket.
fn parted<'a>(words: &'a [Word], sign: &str) -> Option<(&'a [Word], &'a [Word])> {
   let mut depth = 0_i32;

   for (at, word) in words.iter().enumerate() {
      match word {
         Word::Sign(own) if *own == sign && depth == 0 => return Some((&words[..at], &words[at + 1..])),
         Word::Sign("(" | "[" | "{") => depth += 1,
         Word::Sign(")" | "]" | "}") => depth -= 1,
         _ => {}
      }
   }

   None
}

fn starts_with(line: &Line, name: &str) -> bool {
   matches!(line.words.first(), Some(Word::Name(own)) if own == name)
}

/// The names among some words.
fn names_in(words: &[Word]) -> Vec<String> {
   let names = words.iter().filter_map(|word| match word {
      Word::Name(name) => Some(name.clone()),
      _ => None,
   });
   names.collect()
}

/// The names a line and the block below it give values.
fn assigned(line: &Line) -> Vec<String> {
   let mut names = match (starts_with(line, "class"), parted(&line.words, "=")) {
      (true, _) => names_in(&line.words[1..]).into_iter().take(1).collect(),
      (false, Some((target, _))) => names_in(target),
      (false, None) => Vec::new(),
   };
   names.extend(line.block.iter().flat_map(assigned));
   names
}

impl Connector<'_> {
   // -- modules ------------------------------------------------------------------------------------------------------

   /// The file of a module: a package's folder or a file.
   fn module_file(folder: &Path, dotted: &str) -> Option<PathBuf> {
      let path = dotted
         .split('.')
         .filter(|part| !part.is_empty())
         .fold(folder.to_path_buf(), |path, part| path.join(part));
      let own = [path.join(PACKAGE_FILE), path.with_extension("py")];
      own.into_iter().find(|file| file.is_file())
   }

   fn module(&self, file: &Path) -> Run<Rc<RefCell<Names>>> {
      if let Some(names) = self.modules.borrow().get(file) {
         return Ok(Rc::clone(names));
      }

      let names: Rc<RefCell<Names>> = Rc::default();
      self
         .modules
         .borrow_mut()
         .insert(file.to_path_buf(), Rc::clone(&names));
      let text = std::fs::read_to_string(file).map_err(|_| Stop::Unread)?;

      for line in lines_of(&text).ok_or(Stop::Unread)? {
         let mut own = names.borrow().clone();

         // What a module cannot do here only matters when register(c) uses it.
         match self.line(&line, &mut own, file) {
            Ok(_) => {}
            Err(Stop::Unread) => {
               let named = assigned(&line).into_iter();
               own.extend(named.map(|name| (name, Value::Unread)));
            }
            Err(wrong) => return Err(wrong),
         }

         names.replace(own);
      }

      Ok(names)
   }

   /// "from .package import NAME as OTHER, ...": other modules of the plugin; anything else stays unread.
   fn import(&self, line: &Line, names: &mut Names, file: &Path) -> Run<()> {
      let words = &line.words[1..];
      let dots = words.iter().take_while(|word| **word == Word::Sign(".")).count();
      let split = words
         .iter()
         .position(|word| *word == Word::Name("import".to_string()));
      let Some(split) = split.filter(|_| dots > 0 && starts_with(line, "from")) else {
         names.extend(
            names_in(&line.words)
               .into_iter()
               .map(|name| (name, Value::Unread)),
         );
         return Ok(());
      };
      let folder = file.ancestors().nth(dots).ok_or(Stop::Unread)?;
      let module = names_in(&words[dots..split]).join(".");
      let imported = words[split + 1..]
         .split(|word| *word == Word::Sign(","))
         .map(names_in);

      for part in imported.filter(|part| !part.is_empty()) {
         let (Some(name), Some(shown)) = (part.first(), part.last()) else {
            continue;
         };
         let inside = Self::module_file(folder, &format!("{module}.{name}"));
         let value = match (inside, Self::module_file(folder, &module)) {
            (Some(own), _) => Value::Module(own),
            (None, Some(own)) => {
               let found = self.module(&own)?.borrow().get(name).cloned();
               found.unwrap_or(Value::Unread)
            }
            (None, None) => Value::Unread,
         };
         names.insert(shown.clone(), value);
      }

      Ok(())
   }

   // -- lines --------------------------------------------------------------------------------------------------------

   fn count_step(&self) -> Run<()> {
      self.steps.set(self.steps.get() + 1);
      (self.steps.get() < MOST_STEPS).then_some(()).ok_or(Stop::Unread)
   }

   /// The lines of a block, with what follows its ":" on the same line first.
   fn block(line: &Line, colon: &[Word]) -> Vec<Line> {
      let mut lines = Vec::new();

      if !colon.is_empty() {
         lines.push(Line {
            words: colon.to_vec(),
            block: Vec::new(),
         });
      }

      lines.extend(line.block.iter().cloned());
      lines
   }

   fn lines(&self, lines: &[Line], names: &mut Names, file: &Path) -> Run<Flow> {
      let mut at = 0;

      while let Some(line) = lines.get(at) {
         at += 1;

         if starts_with(line, "if") {
            let mut is_done = false;
            let mut branch = Some(line);

            while let Some(own) = branch {
               let (head, rest) = parted(&own.words, ":").ok_or(Stop::Unread)?;
               let is_else = starts_with(own, "else");
               let holds = !is_done && (is_else || self.value(&head[1..], names)?.is_true());

               if holds {
                  is_done = true;

                  if let Flow::Return(value) = self.lines(&Self::block(own, rest), names, file)? {
                     return Ok(Flow::Return(value));
                  }
               }

               branch = lines
                  .get(at)
                  .filter(|next| starts_with(next, "elif") || starts_with(next, "else"));
               at += usize::from(branch.is_some());
            }

            continue;
         }

         if let Flow::Return(value) = self.line(line, names, file)? {
            return Ok(Flow::Return(value));
         }
      }

      Ok(Flow::Next)
   }

   fn line(&self, line: &Line, names: &mut Names, file: &Path) -> Run<Flow> {
      self.count_step()?;
      let words = line.words.as_slice();

      match words.first() {
         Some(Word::Name(name)) => match name.as_str() {
            "pass" => return Ok(Flow::Next),
            "import" | "from" => {
               self.import(line, names, file)?;
               return Ok(Flow::Next);
            }
            "def" => {
               let (Some(Word::Name(name)), Some((head, rest))) = (words.get(1), parted(words, ":")) else {
                  return Err(Stop::Unread);
               };
               let head = parted(head, "->").map_or(head, |(head, _)| head);
               let [_, _, Word::Sign("("), arguments @ .., Word::Sign(")")] = head else {
                  return Err(Stop::Unread);
               };
               let function = Function {
                  arguments: arguments.to_vec(),
                  lines: Self::block(line, rest),
                  module: file.to_path_buf(),
               };
               names.insert(name.clone(), Value::Function(Rc::new(function)));
               return Ok(Flow::Next);
            }
            "return" => {
               let value = match &words[1..] {
                  [] => Value::Data(Json::Null),
                  words => self.value(words, names)?,
               };
               return Ok(Flow::Return(value));
            }
            "for" => return self.each_item(line, names, file),
            "class" | "if" | "while" | "with" | "try" | "except" | "finally" | "else" | "elif" | "assert"
            | "raise" | "del" | "global" | "nonlocal" | "async" | "break" | "continue" => {
               return Err(Stop::Unread);
            }
            _ => {}
         },
         None | Some(Word::Sign("@")) => return Err(Stop::Unread),
         _ => {}
      }

      if let Some((target, value)) = parted(words, "+=") {
         let sum = combined("+", &self.value(target, names)?, &self.value(value, names)?);
         let name = read_words(target, Parser::name)?;
         names.insert(name, sum.ok_or(Stop::Unread)?);
         return Ok(Flow::Next);
      }

      let Some((target, value)) = parted(words, "=") else {
         self.value(words, names)?;
         return Ok(Flow::Next);
      };
      // "NAME: type = value"
      let target = parted(target, ":").map_or(target, |(name, _)| name);
      let value = self.value(value, names)?;

      if let Some((holder, entry)) = target
         .strip_suffix(&[Word::Sign("]")])
         .and_then(|target| parted_last(target))
      {
         let holder = read_words(holder, Parser::name)?;
         let key = self.value(entry, names)?;
         let (Some(Value::Dictionary(entries)), Some(key)) = (names.get_mut(&holder), key.as_text()) else {
            return Err(Stop::Unread);
         };
         entries.insert(key.to_string(), value);
         return Ok(Flow::Next);
      }

      let targets = read_words(target, Parser::names)?;
      let is_one = targets.len() == 1 && !target.contains(&Word::Sign(","));
      Self::name_values(names, &targets, value, is_one)?;
      Ok(Flow::Next)
   }

   fn name_values(names: &mut Names, targets: &[String], value: Value, is_one: bool) -> Run<()> {
      if is_one {
         names.insert(targets[0].clone(), value);
         return Ok(());
      }

      let items = value
         .items()
         .filter(|items| items.len() == targets.len())
         .ok_or(Stop::Unread)?;
      names.extend(targets.iter().cloned().zip(items));
      Ok(())
   }

   fn each_item(&self, line: &Line, names: &mut Names, file: &Path) -> Run<Flow> {
      let (head, rest) = parted(&line.words, ":").ok_or(Stop::Unread)?;
      let mut parser = Parser::new(&head[1..]);
      let targets = parser.names().ok_or(Stop::Unread)?;
      parser.takes("in").then_some(()).ok_or(Stop::Unread)?;
      let items = parser.values().ok_or(Stop::Unread)?;
      let lines = Self::block(line, rest);

      for item in self.run(&items, names)?.items().ok_or(Stop::Unread)? {
         Self::name_values(names, &targets, item, targets.len() == 1)?;

         if let Flow::Return(value) = self.lines(&lines, names, file)? {
            return Ok(Flow::Return(value));
         }
      }

      Ok(Flow::Next)
   }

   // -- values -------------------------------------------------------------------------------------------------------

   fn value(&self, words: &[Word], names: &Names) -> Run<Value> {
      self.run(&read_words(words, Parser::values)?, names)
   }

   fn given(&self, arguments: &[Argument], names: &Names) -> Run<Given> {
      let mut given = Given::default();

      for argument in arguments {
         match argument {
            Argument::Plain(value) => given.plain.push(self.run(value, names)?),
            Argument::Spread(value) => given
               .plain
               .extend(self.run(value, names)?.items().ok_or(Stop::Unread)?),
            Argument::Named(name, value) => {
               given.named.insert(name.clone(), self.run(value, names)?);
            }
            Argument::SpreadNamed(value) => match self.run(value, names)? {
               Value::Dictionary(entries) => given.named.extend(entries),
               _ => return Err(Stop::Unread),
            },
         }
      }

      Ok(given)
   }

   fn run(&self, expression: &Expression, names: &Names) -> Run<Value> {
      self.count_step()?;
      let found = match expression {
         Expression::Value(word) => match word {
            Word::Whole(number) => Value::Data((*number).into()),
            Word::Decimal(number) => Value::Data(Json::Decimal(*number)),
            Word::Text(text) => Value::text(text),
            _ => Value::Unread,
         },
         Expression::Name(name) => match name.as_str() {
            "None" => Value::Data(Json::Null),
            "True" => Value::Data(true.into()),
            "False" => Value::Data(false.into()),
            _ => names
               .get(name)
               .cloned()
               .unwrap_or_else(|| Value::Method(Box::new(Value::Unread), name.clone())),
         },
         Expression::List(items) => Value::List(self.given(items, names)?.plain),
         Expression::Dictionary(entries) => {
            let mut found = IndexMap::new();

            for (key, value) in entries {
               let key = self.run(key, names)?;
               let key = key.as_text().ok_or(Stop::Unread)?.to_string();
               found.insert(key, self.run(value, names)?);
            }

            Value::Dictionary(found)
         }
         Expression::Filled(parts) => {
            let mut text = String::new();

            for part in parts {
               text.push_str(&self.run(part, names)?.shown().ok_or(Stop::Unread)?);
            }

            Value::text(&text)
         }
         Expression::Attribute(value, name) => match self.run(value, names)? {
            Value::Declarations => Value::Declaring(name.clone()),
            Value::Module(file) => {
               let found = self.module(&file)?.borrow().get(name).cloned();
               found.ok_or(Stop::Unread)?
            }
            Value::Unread => Value::Unread,
            value => Value::Method(Box::new(value), name.clone()),
         },
         Expression::Entry(value, entry) => {
            let (value, entry) = (self.run(value, names)?, self.run(entry, names)?);

            match (&value, entry.as_text()) {
               (Value::Dictionary(entries), Some(key)) => entries.get(key).cloned().ok_or(Stop::Unread)?,
               _ => {
                  let items = value.items().ok_or(Stop::Unread)?;
                  let at = entry.as_whole().ok_or(Stop::Unread)?;
                  let at = if at < 0 { at + items.len() as i64 } else { at };
                  let at = usize::try_from(at).map_err(|_| Stop::Unread)?;
                  items.get(at).cloned().ok_or(Stop::Unread)?
               }
            }
         }
         Expression::Call(function, arguments) => {
            let function = self.run(function, names)?;
            let given = self.given(arguments, names)?;
            self.call(&function, given)?
         }
         Expression::One(sign, value) => {
            let value = self.run(value, names)?;

            match *sign {
               "not" => Value::Data((!value.is_true()).into()),
               _ => combined("-", &Value::Data(0.into()), &value).ok_or(Stop::Unread)?,
            }
         }
         Expression::Two(sign, left, right) => {
            let left = self.run(left, names)?;

            match *sign {
               "or" if left.is_true() => left,
               "and" if !left.is_true() => left,
               "or" | "and" => self.run(right, names)?,
               _ => combined(sign, &left, &self.run(right, names)?).ok_or(Stop::Unread)?,
            }
         }
         Expression::Choice { condition, yes, no } => {
            let holds = self.run(condition, names)?.is_true();
            self.run(if holds { yes } else { no }, names)?
         }
         Expression::Each {
            key,
            value,
            names: targets,
            items,
            condition,
         } => {
            let mut own = names.clone();
            let mut list = Vec::new();
            let mut entries = IndexMap::new();

            for item in self.run(items, names)?.items().ok_or(Stop::Unread)? {
               Self::name_values(&mut own, targets, item, targets.len() == 1)?;

               if let Some(condition) = condition
                  && !self.run(condition, &own)?.is_true()
               {
                  continue;
               }

               match key {
                  Some(key) => {
                     let key = self.run(key, &own)?.as_text().ok_or(Stop::Unread)?.to_string();
                     entries.insert(key, self.run(value, &own)?);
                  }
                  None => list.push(self.run(value, &own)?),
               }
            }

            match key {
               Some(_) => Value::Dictionary(entries),
               None => Value::List(list),
            }
         }
      };
      Ok(found)
   }

   fn call(&self, function: &Value, given: Given) -> Run<Value> {
      match function {
         Value::Function(function) => self.call_own(function, given),
         Value::Declaring(name) => self.declare(name, given),
         Value::Method(value, name) => method(value, name, &given).ok_or(Stop::Unread),
         _ => Err(Stop::Unread),
      }
   }

   fn call_own(&self, function: &Function, mut given: Given) -> Run<Value> {
      if self.depth.get() >= MOST_DEPTH {
         return Err(Stop::Unread);
      }

      let mut names = self.module(&function.module)?.borrow().clone();
      let mut rest = function.arguments.as_slice();

      while !rest.is_empty() {
         let (argument, after) = parted(rest, ",").unwrap_or((rest, &[]));
         rest = after;
         let (declared, default) =
            parted(argument, "=").map_or((argument, None), |(name, own)| (name, Some(own)));
         let Some(Word::Name(name)) = declared.first() else {
            return Err(Stop::Unread);
         };
         let value = match (given.take(name), default) {
            (Some(value), _) => value,
            (None, Some(default)) => self.value(default, &names)?,
            (None, None) => return Err(Stop::Unread),
         };
         names.insert(name.clone(), value);
      }

      if !given.plain.is_empty() || !given.named.is_empty() {
         return Err(Stop::Unread);
      }

      self.depth.set(self.depth.get() + 1);
      let flow = self.lines(&function.lines, &mut names, &function.module);
      self.depth.set(self.depth.get() - 1);

      match flow? {
         Flow::Return(value) => Ok(value),
         Flow::Next => Ok(Value::Data(Json::Null)),
      }
   }

   // -- declarations -------------------------------------------------------------------------------------------------

   /// c.attach(), c.integer(), ...
   fn declare(&self, name: &str, mut given: Given) -> Run<Value> {
      let plugin = self.plugin;

      match name {
         "attach" => {
            let at = given.take("point").ok_or(Stop::Unread)?;
            let schema = given.take("schema").ok_or(Stop::Unread)?;
            let shown = at.data().as_ref().map_or(String::new(), repr);
            let Some(at) = at.as_text().and_then(point) else {
               let known = point_names();
               return Err(
                  StudioError::new(format!(
                     "plugin {plugin}: {shown} is no attach point (they are {known})"
                  ))
                  .into(),
               );
            };
            let mut declared = self.declared.borrow_mut();

            if declared.points.contains_key(at.name) {
               return Err(
                  StudioError::new(format!("plugin {plugin}: attaches at {} twice", at.name)).into(),
               );
            }

            match schema {
               Value::Field(schema) if schema.text("type") == Some("block") => {
                  declared.points.insert(at.name.to_string(), schema);
               }
               _ => {
                  return Err(
                     StudioError::new(format!(
                        "plugin {plugin}: attach({shown}, ...) takes c.block(...)"
                     ))
                     .into(),
                  );
               }
            }
         }
         "on_validate" => self.declared.borrow_mut().validates += 1,
         "on_resolve" => self.declared.borrow_mut().resolves += 1,
         "on_emit" => {}
         "on_transform" => {
            return Err(
               StudioError::new(format!("plugin {plugin}: transform hooks are not supported yet")).into(),
            );
         }
         _ => return field(name, given).map(Value::Field),
      }

      Ok(Value::Data(Json::Null))
   }
}

/// The words before the last opening "[" and after it.
fn parted_last(words: &[Word]) -> Option<(&[Word], &[Word])> {
   let at = words.iter().rposition(|word| *word == Word::Sign("["))?;
   Some((&words[..at], &words[at + 1..]))
}

/// A function of a value or of Python itself.
fn method(value: &Value, name: &str, given: &Given) -> Option<Value> {
   if !given.named.is_empty() {
      return None;
   }

   let plain = given.plain.as_slice();
   let whole = |at: usize| plain.get(at).and_then(Value::as_whole);

   if matches!(value, Value::Unread) {
      return match (name, plain) {
         ("range", _) => {
            let (first, end) = match plain.len() {
               1 => (0, whole(0)?),
               2 => (whole(0)?, whole(1)?),
               _ => return None,
            };
            let items = (first..end)
               .take(MOST_STEPS)
               .map(|number| Value::Data(number.into()));
            Some(Value::List(items.collect()))
         }
         ("len", [items]) => Some(Value::Data(i64::try_from(items.items()?.len()).ok()?.into())),
         ("list" | "tuple", [items]) => items.items().map(Value::List),
         ("dict", [Value::Dictionary(entries)]) => Some(Value::Dictionary(entries.clone())),
         ("str", [value]) => value.shown().map(|text| Value::text(&text)),
         ("enumerate", [items]) => {
            let items = (0_i64..).zip(items.items()?);
            let pairs = items.map(|(at, item)| Value::List(vec![Value::Data(at.into()), item]));
            Some(Value::List(pairs.collect()))
         }
         ("sorted", [items]) => {
            let mut texts: Vec<String> = items
               .items()?
               .iter()
               .map(|item| item.as_text().map(str::to_string))
               .collect::<Option<_>>()?;
            texts.sort();
            Some(Value::List(texts.iter().map(|text| Value::text(text)).collect()))
         }
         _ => None,
      };
   }

   if let Value::Dictionary(entries) = value {
      return match name {
         "keys" => value.items().map(Value::List),
         "values" => Some(Value::List(entries.values().cloned().collect())),
         "items" => {
            let pairs = entries
               .iter()
               .map(|(key, value)| Value::List(vec![Value::text(key), value.clone()]));
            Some(Value::List(pairs.collect()))
         }
         _ => None,
      };
   }

   let text = value.as_text()?;

   match (name, plain) {
      ("upper", []) => Some(Value::text(&text.to_uppercase())),
      ("lower", []) => Some(Value::text(&text.to_lowercase())),
      ("capitalize", []) => {
         let mut letters = text.chars();
         let first: String = letters.next().into_iter().flat_map(char::to_uppercase).collect();
         Some(Value::text(&format!(
            "{first}{}",
            letters.as_str().to_lowercase()
         )))
      }
      ("replace", [old, new]) => Some(Value::text(&text.replace(old.as_text()?, new.as_text()?))),
      ("join", [items]) => {
         let items = items.items()?;
         let texts: Vec<&str> = items.iter().map(Value::as_text).collect::<Option<_>>()?;
         Some(Value::text(&texts.join(text)))
      }
      ("split", []) => Some(Value::List(text.split_whitespace().map(Value::text).collect())),
      _ => None,
   }
}

/// What a plugin's connector declares; nothing when it is more Python than is read here.
pub fn read(plugin: &str, folder: &Path, module: &str) -> Outcome<Option<Declared>> {
   let Some(file) = Connector::module_file(folder, module) else {
      refuse!(
         "plugin {plugin}: no module {} in {}",
         repr_text(module),
         folder.display()
      );
   };
   let connector = Connector {
      plugin,
      modules: RefCell::default(),
      declared: RefCell::default(),
      steps: Cell::new(0),
      depth: Cell::new(0),
   };
   let register = connector
      .module(&file)
      .map(|names| names.borrow().get(REGISTER).cloned());
   let done = register.and_then(|register| match register {
      Some(Value::Unread) => Err(Stop::Unread),
      Some(function @ Value::Function(_)) => {
         let given = Given {
            plain: vec![Value::Declarations],
            ..Given::default()
         };
         connector.call(&function, given).map(|_| ())
      }
      _ => Err(StudioError::new(format!("plugin {plugin}: {module} defines no register(c)")).into()),
   });

   match done {
      Ok(()) => {
         let declared = connector.declared.into_inner();

         if declared.points.is_empty() {
            refuse!("plugin {plugin}: its connector attaches nowhere (c.attach(point, c.block(...)))");
         }

         Ok(Some(declared))
      }
      Err(Stop::Unread) => Ok(None),
      Err(Stop::Wrong(problem)) => Err(problem),
   }
}
