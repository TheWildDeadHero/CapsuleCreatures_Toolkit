//! The command line's grammar: commands inside commands, with positional arguments and options. It reads arguments
//! by the rules of Python's argparse, so a script written for `capsule-studio` runs unchanged.

mod arguments;
mod help;
mod reading;

use std::collections::HashMap;
use std::rc::Rc;

use studio_core::json::repr_text;
use studio_core::python_text::BY_PREFIX;
use studio_core::{Outcome, StudioError};

/// How many words an argument takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Count {
   /// None: the option itself is the value.
   Zero,
   /// One.
   One,
   /// One or none.
   Optional,
   /// Any number.
   Any,
   /// At least one.
   Some,
   /// This many.
   Exactly(usize),
}

impl Count {
   fn lowest(self) -> usize {
      match self {
         Self::Zero | Self::Optional | Self::Any => 0,
         Self::One | Self::Some => 1,
         Self::Exactly(count) => count,
      }
   }

   fn highest(self) -> usize {
      match self {
         Self::Zero => 0,
         Self::One | Self::Optional => 1,
         Self::Any | Self::Some => usize::MAX,
         Self::Exactly(count) => count,
      }
   }

   fn is_list(self) -> bool {
      matches!(self, Self::Any | Self::Some | Self::Exactly(_))
   }

   fn problem(self) -> String {
      match self {
         Self::Zero | Self::One => "expected one argument".to_string(),
         Self::Optional | Self::Any => "expected at most one argument".to_string(),
         Self::Some => "expected at least one argument".to_string(),
         Self::Exactly(1) => "expected 1 argument".to_string(),
         Self::Exactly(count) => format!("expected {count} arguments"),
      }
   }
}

/// What the words of an argument are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
   Text,
   Whole,
   Prefixed,
   Decimal,
}

/// The value of an argument.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Value {
   Flag(bool),
   One(String),
   Many(Vec<String>),
   /// The values of an option that may be given again and again.
   Each(Vec<Vec<String>>),
}

/// One argument of a command.
#[derive(Debug)]
pub struct Argument {
   /// The option's names, or none for a positional argument.
   names: Vec<String>,
   dest: String,
   metavar: String,
   help: String,
   count: Count,
   form: Form,
   choices: Vec<String>,
   required: bool,
   repeats: bool,
   default: Option<Value>,
   /// What an option without words sets.
   sets: bool,
   /// Arguments with the same number exclude each other.
   group: Option<usize>,
}

impl Argument {
   fn new(names: &str) -> Self {
      let names: Vec<String> = names.split_whitespace().map(str::to_string).collect();
      let is_option = names[0].starts_with('-');
      let long = names
         .iter()
         .find(|name| name.starts_with("--"))
         .unwrap_or(&names[0]);
      let dest = long.trim_start_matches('-').to_string();
      Self {
         dest: if is_option { dest.replace('-', "_") } else { dest },
         names: if is_option { names } else { Vec::new() },
         metavar: String::new(),
         help: String::new(),
         count: Count::One,
         form: Form::Text,
         choices: Vec::new(),
         required: !is_option,
         repeats: false,
         default: None,
         sets: true,
         group: None,
      }
   }

   /// Takes one word or none (nargs "?").
   pub fn optional(&mut self) -> &mut Self {
      self.count = Count::Optional;
      self.required = false;
      self
   }

   /// Takes any number of words (nargs "*").
   pub fn any(&mut self) -> &mut Self {
      self.count = Count::Any;
      self.required = false;
      self
   }

   /// Takes one word or more (nargs "+").
   pub fn some(&mut self) -> &mut Self {
      self.count = Count::Some;
      self
   }

   /// Takes a number of words.
   pub fn exactly(&mut self, count: usize) -> &mut Self {
      self.count = Count::Exactly(count);
      self
   }

   /// An option without words; true when it is given.
   pub fn flag(&mut self) -> &mut Self {
      self.count = Count::Zero;
      self.default = Some(Value::Flag(false));
      self
   }

   /// An option without words; false when it is given.
   pub fn flag_off(&mut self) -> &mut Self {
      self.count = Count::Zero;
      self.sets = false;
      self.default = Some(Value::Flag(true));
      self
   }

   /// An option without words; true or false when it is given, nothing when it is not.
   pub fn maybe_flag(&mut self, sets: bool) -> &mut Self {
      self.count = Count::Zero;
      self.sets = sets;
      self
   }

   /// May be given again and again (action "append").
   pub fn repeats(&mut self) -> &mut Self {
      self.repeats = true;
      self
   }

   /// Its words are whole numbers.
   pub fn whole(&mut self) -> &mut Self {
      self.form = Form::Whole;
      self
   }

   /// Its words are whole numbers in the base their prefix names ("0x1F").
   pub fn prefixed(&mut self) -> &mut Self {
      self.form = Form::Prefixed;
      self
   }

   /// Its words are numbers.
   pub fn decimal(&mut self) -> &mut Self {
      self.form = Form::Decimal;
      self
   }

   /// The words it takes.
   pub fn choices<T: ToString>(&mut self, choices: impl IntoIterator<Item = T>) -> &mut Self {
      self.choices = choices.into_iter().map(|choice| choice.to_string()).collect();
      self
   }

   /// What it is when it is not given.
   pub fn default(&mut self, value: impl ToString) -> &mut Self {
      self.default = Some(Value::One(value.to_string()));
      self
   }

   /// The name the command reads it by.
   pub fn dest(&mut self, name: &str) -> &mut Self {
      self.dest = name.to_string();
      self
   }

   /// What the help calls its words.
   pub fn metavar(&mut self, name: &str) -> &mut Self {
      self.metavar = name.to_string();
      self
   }

   /// What the help says.
   pub fn help(&mut self, text: impl Into<String>) -> &mut Self {
      self.help = text.into();
      self
   }

   /// An option that has to be given.
   pub fn required(&mut self) -> &mut Self {
      self.required = true;
      self
   }

   /// Puts it in a group of arguments that exclude each other ([`Parser::group`]).
   pub fn within(&mut self, group: usize) -> &mut Self {
      self.group = Some(group);
      self
   }

   /// What a message about it calls it.
   fn title(&self) -> String {
      match (
         self.names.is_empty(),
         self.metavar.is_empty(),
         self.choices.is_empty(),
      ) {
         (false, ..) => self.names.join("/"),
         (true, false, _) => self.metavar.clone(),
         _ => self.dest.clone(),
      }
   }

   fn fault(&self, text: impl AsRef<str>) -> String {
      format!("argument {}: {}", self.title(), text.as_ref())
   }

   /// A word in the form the argument has.
   fn checked(&self, word: &str) -> Result<String, String> {
      let invalid = |kind: &str| self.fault(format!("invalid {kind} value: {}", repr_text(word)));
      let value = match self.form {
         Form::Text => word.to_string(),
         Form::Whole => whole_number(word).ok_or_else(|| invalid("int"))?.to_string(),
         Form::Prefixed => studio_core::python_text::whole_number(word, BY_PREFIX)
            .ok_or_else(|| invalid("<lambda>"))?
            .to_string(),
         Form::Decimal => word
            .trim()
            .parse::<f64>()
            .map_err(|_| invalid("float"))?
            .to_string(),
      };

      if self.choices.is_empty() || self.choices.contains(&value) {
         return Ok(value);
      }

      let shown: Vec<String> = self.choices.iter().map(|choice| repr_text(choice)).collect();
      Err(self.fault(format!(
         "invalid choice: {} (choose from {})",
         repr_text(&value),
         shown.join(", ")
      )))
   }
}

/// A whole number as Python's int() reads it.
pub fn whole_number(word: &str) -> Option<i64> {
   let trimmed = word.trim();
   let digits = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
   let is_separated = digits.starts_with('_') || digits.ends_with('_') || digits.contains("__");
   let is_number = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit() || c == '_');
   (is_number && !is_separated).then(|| trimmed.replace('_', "").parse().ok())?
}

/// What a command does.
pub type Run = Rc<dyn Fn(&Arguments) -> Outcome<u8>>;

/// A command, or a group of commands.
#[derive(Default)]
pub struct Parser {
   name: String,
   /// What its own help page says about it.
   description: String,
   /// What the list of commands says about it.
   help: String,
   arguments: Vec<Argument>,
   /// Commands inside it.
   commands: Vec<Parser>,
   command_metavar: String,
   groups: Vec<bool>,
   run: Option<Run>,
}

impl Parser {
   /// The top of the command line.
   pub fn new(name: &str, description: &str) -> Self {
      Self {
         name: name.to_string(),
         description: description.to_string(),
         ..Self::default()
      }
   }

   /// Adds a command inside this one.
   pub fn command(&mut self, name: &str, help: impl Into<String>) -> &mut Self {
      // As argparse names it: with the arguments that come before the inner command.
      let before = self
         .arguments
         .iter()
         .filter(|argument| argument.names.is_empty())
         .map(Argument::words_shown);
      let full = std::iter::once(self.name.clone())
         .chain(before)
         .chain([name.to_string()])
         .collect::<Vec<_>>();
      let full = full.join(" ");
      self.commands.push(Self {
         name: full,
         help: help.into(),
         ..Self::default()
      });
      self.commands.last_mut().expect("just added")
   }

   /// A command added earlier, to add more to it.
   pub fn existing(&mut self, name: &str) -> Option<&mut Self> {
      self
         .commands
         .iter_mut()
         .find(|command| command.last_name() == name)
   }

   /// Puts the inner commands in the order the help lists them in. Ones that are not named stay at the end.
   pub fn in_order(&mut self, names: &str) -> &mut Self {
      let names: Vec<&str> = names.split_whitespace().collect();
      self.commands.sort_by_key(|command| {
         let place = names.iter().position(|name| *name == command.last_name());
         place.unwrap_or(names.len())
      });
      self
   }

   /// What the help and messages call the inner commands.
   pub fn commands_named(&mut self, metavar: &str) -> &mut Self {
      self.command_metavar = metavar.to_string();
      self
   }

   /// Adds an argument: a name for a positional one, or an option's names ("-o --output").
   pub fn argument(&mut self, names: &str) -> &mut Argument {
      self.arguments.push(Argument::new(names));
      self.arguments.last_mut().expect("just added")
   }

   /// Starts a group of arguments that exclude each other ([`Argument::within`]).
   pub fn group(&mut self, required: bool) -> usize {
      self.groups.push(required);
      self.groups.len() - 1
   }

   /// What the command does.
   pub fn run(&mut self, action: impl Fn(&Arguments) -> Outcome<u8> + 'static) -> &mut Self {
      self.run = Some(Rc::new(action));
      self
   }

   fn last_name(&self) -> &str {
      self.name.rsplit(' ').next().unwrap_or_default()
   }

   /// Reads a command line. The error is what to print and the exit status.
   pub fn parse(&self, words: &[String]) -> Result<Parsed, Stop> {
      let mut arguments = Arguments::default();
      let mut extras = Vec::new();
      let run = self.read(words, &mut arguments, &mut extras)?;

      if !extras.is_empty() {
         return Err(self.stop(format!("unrecognized arguments: {}", extras.join(" "))));
      }

      Ok(Parsed { run, arguments })
   }

   fn stop(&self, problem: String) -> Stop {
      Stop {
         text: format!("{}\n{}: error: {problem}\n", self.usage(), self.name),
         status: USAGE_ERROR,
      }
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// The option a word names, with the value given after "=".
   fn option_of<'a>(&'a self, word: &str) -> Result<Word<'a>, Stop> {
      if !word.starts_with('-') || word.len() == 1 {
         return Ok(Word::Value);
      }

      let options = || {
         self
            .arguments
            .iter()
            .flat_map(|own| own.names.iter().map(move |name| (name.as_str(), own)))
      };

      if let Some((_, found)) = options().find(|(name, _)| *name == word) {
         return Ok(Word::Option(found, None));
      }

      if word == HELP[0] || word == HELP[1] {
         return Ok(Word::Help);
      }

      let (name, given) = match word.split_once('=') {
         Some((name, given)) => (name, Some(given.to_string())),
         None => (word, None),
      };

      if let Some((_, found)) = options().find(|(own, _)| *own == name) {
         return Ok(Word::Option(found, given));
      }

      if word.starts_with("--") {
         let matches: Vec<(&str, &Argument)> = options().filter(|(own, _)| own.starts_with(name)).collect();

         match matches[..] {
            [] => {}
            [(_, found)] => return Ok(Word::Option(found, given)),
            _ => {
               let names: Vec<&str> = matches.iter().map(|(own, _)| *own).collect();
               let problem = format!("ambiguous option: {word} could match {}", names.join(", "));
               return Err(self.stop(problem));
            }
         }
      } else if let Some((_, found)) = options().find(|(own, _)| own.len() == SHORT && word.starts_with(own))
      {
         // A short option with its value right after it: -n5.
         return Ok(Word::Option(found, Some(word[SHORT..].to_string())));
      }

      let is_negative_number = word[1..].parse::<f64>().is_ok();
      Ok(if is_negative_number || word.contains(' ') {
         Word::Value
      } else {
         Word::Unknown
      })
   }

   fn read(
      &self,
      words: &[String],
      arguments: &mut Arguments,
      extras: &mut Vec<String>,
   ) -> Result<Option<Run>, Stop> {
      for argument in &self.arguments {
         if let Some(default) = &argument.default {
            arguments
               .values
               .entry(argument.dest.clone())
               .or_insert_with(|| default.clone());
         }
      }

      let mut kinds = Vec::new();
      let mut only_values = false;
      let mut kept = Vec::new();

      for word in words {
         if !only_values && word == "--" {
            only_values = true;

            // The words after it belong to the inner command, which has to see it too.
            if self.commands.is_empty() {
               continue;
            }
         }

         kinds.push(if only_values {
            Word::Value
         } else {
            self.option_of(word)?
         });
         kept.push(word.clone());
      }

      let mut reading = Reading {
         parser: self,
         words: kept,
         kinds,
         left: self
            .arguments
            .iter()
            .filter(|argument| argument.names.is_empty())
            .collect(),
         seen: Vec::new(),
         needs_command: !self.commands.is_empty(),
         run: self.run.clone(),
      };
      let mut at = 0;
      let last_option = reading
         .kinds
         .iter()
         .rposition(|kind| !matches!(kind, Word::Value));

      while last_option.is_some_and(|last| at <= last) {
         let next = (at..)
            .find(|&i| !matches!(reading.kinds[i], Word::Value))
            .expect("an option is left");

         if next != at {
            let stopped = reading.take_values(at, arguments, extras)?;

            if stopped > at {
               at = stopped;
               continue;
            }

            extras.extend_from_slice(&reading.words[at..next]);
            at = next;
         }

         at = reading.take_option(at, arguments, extras)?;
      }

      let stopped = reading.take_values(at, arguments, extras)?;
      extras.extend_from_slice(reading.words.get(stopped..).unwrap_or_default());
      reading.finish(arguments)
   }
}

/// Exit status of a wrong command line.
pub const USAGE_ERROR: u8 = 2;

/// The options every command has.
const HELP: [&str; 2] = ["-h", "--help"];

/// Length of an option such as "-n".
const SHORT: usize = 2;

/// Why a command line was not run: what to print, and the exit status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
   /// What to print; help goes to the output, problems to the errors.
   pub text: String,
   /// The exit status: 0 for help.
   pub status: u8,
}

/// A command line that was understood.
pub struct Parsed {
   run: Option<Run>,
   arguments: Arguments,
}

impl Parsed {
   /// Runs the command. Gives the exit status.
   pub fn run(&self) -> Outcome<u8> {
      match &self.run {
         Some(run) => run(&self.arguments),
         None => Err(StudioError::new("this command does nothing by itself")),
      }
   }
}

/// What a word of the command line is.
enum Word<'a> {
   Value,
   Help,
   Unknown,
   Option(&'a Argument, Option<String>),
}

/// A command line half read.
struct Reading<'a> {
   parser: &'a Parser,
   words: Vec<String>,
   kinds: Vec<Word<'a>>,
   /// Positional arguments not read yet.
   left: Vec<&'a Argument>,
   seen: Vec<&'a Argument>,
   needs_command: bool,
   run: Option<Run>,
}

impl<'a> Reading<'a> {
   fn stop(&self, problem: String) -> Stop {
      self.parser.stop(problem)
   }
}

/// The values a command line gave.
#[derive(Clone, Debug, Default)]
pub struct Arguments {
   values: HashMap<String, Value>,
}

#[cfg(test)]
mod tests {
   use super::*;

   fn words(line: &str) -> Vec<String> {
      line.split_whitespace().map(str::to_string).collect()
   }

   fn sample() -> Parser {
      let mut top = Parser::new("studio", "");
      top.argument("--project");
      let map = top.command("map", "");
      map.argument("world");
      map.argument("map");
      map.commands_named("ACTION");
      let paint = map.command("paint", "");
      paint.argument("metatile");
      paint.argument("x").whole();
      paint.argument("y").whole();
      paint.argument("x2").whole().optional();
      paint.argument("--bg").whole().choices(0..4);
      paint.argument("--tag").repeats();
      paint.run(|_| Ok(0));
      let sets = map.command("tilesets", "");
      sets.argument("tilesets").any();
      sets.argument("--group");
      sets.run(|_| Ok(0));
      top
   }

   fn problem(line: &str) -> String {
      let stop = sample().parse(&words(line)).err().expect("the line is wrong");
      stop.text.lines().last().unwrap_or_default().to_string()
   }

   #[test]
   fn reads_nested_commands() {
      let parsed = sample()
         .parse(&words("map w.json cave paint a/b -1 2 --bg 3 --tag a --tag=b"))
         .unwrap_or_else(|_| panic!("the line is fine"));
      let given = &parsed.arguments;
      assert_eq!(
         (given.text("world"), given.text("map"), given.text("metatile")),
         ("w.json", "cave", "a/b")
      );
      assert_eq!(
         (given.whole("x"), given.whole("y"), given.maybe_whole("x2")),
         (-1, 2, None)
      );
      assert_eq!((given.whole("bg"), given.each("tag").concat()), (3, words("a b")));
   }

   #[test]
   fn takes_any_number_of_words() {
      let parsed = sample()
         .parse(&words("map w m tilesets one two --group g"))
         .unwrap_or_else(|_| panic!("the line is fine"));
      assert_eq!(parsed.arguments.list("tilesets"), words("one two"));
      assert_eq!(parsed.arguments.maybe("group"), Some("g"));
   }

   #[test]
   fn says_what_is_wrong() {
      let number = "studio map world map paint: error: argument x: invalid int value: 'up'";
      assert_eq!(problem("map w m paint t up 1"), number);
      let missing = "studio map world map paint: error: the following arguments are required: x, y";
      assert_eq!(problem("map w m paint t"), missing);
      let choice = "studio map world map paint: error: argument --bg: invalid choice: '7' (choose from '0', '1', '2', '3')";
      assert_eq!(problem("map w m paint t 1 1 --bg 7"), choice);
      let command =
         "studio map: error: argument ACTION: invalid choice: 'fly' (choose from 'paint', 'tilesets')";
      assert_eq!(problem("map w m fly"), command);
      assert_eq!(
         problem("map w m paint t 1 1 1 1"),
         "studio: error: unrecognized arguments: 1"
      );
      assert_eq!(
         problem("map w m"),
         "studio map: error: the following arguments are required: ACTION"
      );
   }
}
