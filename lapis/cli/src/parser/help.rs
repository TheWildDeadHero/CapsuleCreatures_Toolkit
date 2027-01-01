//! Help pages and usage lines in the layout of Python's argparse: a usage that is too long is wrapped, arguments that
//! exclude each other stand together with bars between them, and help texts are filled beside their names.

use super::{Argument, Count, HELP, Parser};

/// Columns of a terminal that does not say how many it has.
const USUAL_COLUMNS: usize = 80;

/// Columns that stay free at the right.
const MARGIN: usize = 2;

/// Columns before the help texts at most, and the ones they have at least.
const HELP_POSITION: usize = 24;
const LEAST_HELP: usize = 11;
const ROOM_FOR_HELP: usize = 20;

/// How far the arguments are moved in, and how much further the inner commands are.
const INDENT: usize = 2;

/// The start of the usage.
const PREFIX: &str = "usage: ";

/// What the help option does.
const HELP_TEXT: &str = "show this help message and exit";

/// The columns help may fill, as argparse finds them out.
fn columns() -> usize {
   let given = std::env::var("COLUMNS")
      .ok()
      .and_then(|text| text.trim().parse().ok());
   given
      .filter(|columns| *columns > 0)
      .unwrap_or(USUAL_COLUMNS)
      .saturating_sub(MARGIN)
}

fn length(text: &str) -> usize {
   text.chars().count()
}

// -- filling text -----------------------------------------------------------------------------------------------------

fn is_letter(c: char) -> bool {
   c.is_alphabetic() || c == '_'
}

fn is_word(c: char) -> bool {
   c.is_alphanumeric() || c == '_'
}

/// What stands directly before a dash between words.
fn ends_word(c: char) -> bool {
   is_word(c) || "!\"'&.,?".contains(c)
}

/// The parts a text may be broken between: words, the spaces between them, dashes, and the parts of hyphenated words.
fn parts_of(text: &str) -> Vec<String> {
   let text: Vec<char> = text.chars().collect();
   let at = |place: Option<usize>| place.and_then(|place| text.get(place)).copied();
   let is = |place: Option<usize>, test: fn(char) -> bool| at(place).is_some_and(test);
   // Two dashes or more with a word behind them.
   let dashes = |start: usize| {
      let count = text[start..].iter().take_while(|c| **c == '-').count();
      (count > 1 && is(Some(start + count), is_word)).then_some(start + count)
   };
   // Whether a hyphenated word may be broken before this place.
   let breaks_word = |end: usize| {
      let before = |count: usize| end.checked_sub(count);
      let long_enough = is(before(2), is_letter) && is(before(3), is_letter);
      let after_short = is(before(4), is_letter) && at(before(3)) == Some('-') && is(before(2), ends_word);
      let next = end + usize::from(at(Some(end + 1)) == Some('-')) + 1;
      at(before(1)) == Some('-')
         && (long_enough || after_short)
         && is(Some(end), is_letter)
         && is(Some(next), is_letter)
   };
   let mut parts = Vec::new();
   let mut start = 0;

   while start < text.len() {
      let end = if text[start] == ' ' {
         start + text[start..].iter().take_while(|c| **c == ' ').count()
      } else if let Some(end) = dashes(start).filter(|_| is(start.checked_sub(1), ends_word)) {
         end
      } else {
         let mut end = start + 1;

         loop {
            if at(Some(end)) == Some('-') && breaks_word(end + 1) {
               break end + 1;
            }

            if end >= text.len() || text[end] == ' ' || (ends_word(text[end - 1]) && dashes(end).is_some()) {
               break end;
            }

            end += 1;
         }
      };
      parts.push(text[start..end].iter().collect());
      start = end;
   }

   parts
}

/// A text in lines of a width, as Python's textwrap breaks it.
fn filled(text: &str, width: usize) -> Vec<String> {
   let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
   let mut parts = parts_of(&text);
   parts.reverse();
   let mut lines: Vec<String> = Vec::new();

   while !parts.is_empty() {
      if !lines.is_empty() && parts.last().is_some_and(|part| part.trim().is_empty()) {
         parts.pop();
      }

      let mut line = String::new();

      while let Some(part) = parts.pop() {
         if length(&line) + length(&part) <= width {
            line.push_str(&part);
            continue;
         }

         if length(&part) <= width {
            parts.push(part);
            break;
         }

         // A word that fits no line: what there is room for, up to a hyphen if it has one.
         let room = width
            .saturating_sub(length(&line))
            .max(usize::from(line.is_empty()));
         let word: Vec<char> = part.chars().collect();
         let hyphen = word[..room].iter().rposition(|c| *c == '-');
         let hyphen = hyphen.filter(|at| word[..*at].iter().any(|c| *c != '-'));
         let (now, later) = word.split_at(hyphen.map_or(room, |at| at + 1));
         line.extend(now);
         parts.push(later.iter().collect());
         break;
      }

      let line = line.trim_end();

      if !line.is_empty() {
         lines.push(line.to_string());
      }
   }

   lines
}

/// Parts joined by spaces in lines of a width. The first line may have something before it already.
fn joined_lines(parts: &[String], width: usize, indent: usize, first: Option<usize>) -> Vec<String> {
   let mut lines = Vec::new();
   let mut line: Vec<&str> = Vec::new();
   let mut used = first.unwrap_or(indent);

   for part in parts {
      if used + length(part) > width && !line.is_empty() {
         lines.push(line.join(" "));
         line.clear();
         used = indent;
      }

      line.push(part);
      used += length(part) + 1;
   }

   if !line.is_empty() {
      lines.push(line.join(" "));
   }

   let moved_in = " ".repeat(indent);
   lines
      .into_iter()
      .enumerate()
      .map(|(at, line)| match first {
         Some(_) if at == 0 => line,
         _ => format!("{moved_in}{line}"),
      })
      .collect()
}

// -- arguments --------------------------------------------------------------------------------------------------------

impl Argument {
   /// What stands for its words in the help, without how many there are.
   fn word_name(&self) -> String {
      match (self.metavar.is_empty(), self.choices.is_empty()) {
         (false, _) => self.metavar.clone(),
         (true, false) => format!("{{{}}}", self.choices.join(",")),
         _ if self.names.is_empty() => self.dest.clone(),
         _ => self.dest.to_uppercase(),
      }
   }

   /// Its words in the usage.
   pub(super) fn words_shown(&self) -> String {
      let name = self.word_name();
      match self.count {
         Count::Zero => String::new(),
         Count::One => name,
         Count::Optional => format!("[{name}]"),
         Count::Any => format!("[{name} ...]"),
         Count::Some => format!("{name} [{name} ...]"),
         // Each word may have a name of its own.
         Count::Exactly(count) if name.split(' ').count() == count => name,
         Count::Exactly(count) => vec![name; count].join(" "),
      }
   }

   /// How it is given, without the marks of what may be left out.
   fn shown_in_usage(&self) -> String {
      let words = self.words_shown();
      match self.names.first() {
         Some(name) if words.is_empty() => name.clone(),
         Some(name) => format!("{name} {words}"),
         None => words,
      }
   }

   /// What the list of arguments calls it.
   fn heading(&self) -> String {
      if self.names.is_empty() {
         return self.word_name();
      }

      format!("{} {}", self.names.join(", "), self.words_shown())
         .trim_end()
         .to_string()
   }
}

/// A line of the list of arguments: how far it is moved in, its name and its help.
struct Entry<'a> {
   indent: usize,
   name: String,
   help: &'a str,
}

/// The lines of a list whose help texts start at the same place.
fn entry_lines(entries: &[Entry], position: usize, width: usize) -> String {
   let mut lines = String::new();

   for Entry { indent, name, help } in entries {
      let start = " ".repeat(*indent);

      if help.trim().is_empty() {
         lines.push_str(&format!("{start}{name}\n"));
         continue;
      }

      let room = position.saturating_sub(indent + MARGIN);
      let texts = filled(help, width.saturating_sub(position).max(LEAST_HELP));
      let (lead, below) = if length(name) <= room {
         (format!("{start}{name:<room$}  "), String::new())
      } else {
         (format!("{start}{name}\n"), " ".repeat(position))
      };
      lines.push_str(&lead);

      for (at, text) in texts.iter().enumerate() {
         let before = if at == 0 {
            below.clone()
         } else {
            " ".repeat(position)
         };
         lines.push_str(&format!("{before}{text}\n"));
      }
   }

   lines
}

// -- commands ---------------------------------------------------------------------------------------------------------

impl Parser {
   fn options(&self) -> impl Iterator<Item = &Argument> {
      self
         .arguments
         .iter()
         .filter(|argument| !argument.names.is_empty())
   }

   fn positionals(&self) -> impl Iterator<Item = &Argument> {
      self.arguments.iter().filter(|argument| argument.names.is_empty())
   }

   /// What the usage shows, in parts that stay in one line, and how many of them are options.
   fn usage_parts(&self) -> (Vec<String>, usize) {
      let shown: Vec<&Argument> = self.options().chain(self.positionals()).collect();
      // A group is shown as one when its arguments follow each other.
      let group_of = |argument: &Argument| {
         let group = argument.group?;
         let places: Vec<usize> = (0..shown.len())
            .filter(|at| shown[*at].group == Some(group))
            .collect();
         let (first, last) = (*places.first()?, *places.last()?);
         (last + 1 - first == places.len()).then_some((group, first, last))
      };
      let mut parts = vec![format!("[{}]", HELP[0])];

      for (at, argument) in shown.iter().enumerate() {
         let part = argument.shown_in_usage();
         let is_optional = !argument.names.is_empty() && !argument.required;
         parts.push(match group_of(argument) {
            None if is_optional => format!("[{part}]"),
            None => part,
            Some((group, first, last)) => {
               let inside = part.strip_prefix('[').and_then(|part| part.strip_suffix(']'));
               let part = inside.filter(|_| argument.names.is_empty()).unwrap_or(&part);
               let (open, close) = match (self.groups[group], first == last) {
                  (true, true) => ("", ""),
                  (true, false) => ("(", ")"),
                  (false, _) => ("[", "]"),
               };
               let open = if at == first { open } else { "" };
               let close = if at == last { close } else { " |" };
               format!("{open}{part}{close}")
            }
         });
      }

      if !self.commands.is_empty() {
         parts.push(format!("{} ...", self.commands_title()));
      }

      (parts, 1 + self.options().count())
   }

   /// How the command is given.
   pub(super) fn usage(&self) -> String {
      self.usage_in(columns())
   }

   fn usage_in(&self, width: usize) -> String {
      let (parts, options) = self.usage_parts();
      let all = format!("{PREFIX}{} {}", self.name, parts.join(" "));

      if length(&all) <= width {
         return all;
      }

      let (options, positionals) = parts.split_at(options);
      let name = length(PREFIX) + length(&self.name);

      // Beside a short name, below a long one.
      if name * 4 <= width * 3 {
         let named: Vec<String> = std::iter::once(&self.name).chain(options).cloned().collect();
         let mut lines = joined_lines(&named, width, name + 1, Some(length(PREFIX)));
         lines.extend(joined_lines(positionals, width, name + 1, None));
         return format!("{PREFIX}{}", lines.join("\n"));
      }

      let indent = length(PREFIX);
      let mut lines = joined_lines(&parts, width, indent, None);

      if lines.len() > 1 {
         lines = joined_lines(options, width, indent, None);
         lines.extend(joined_lines(positionals, width, indent, None));
      }

      format!("{PREFIX}{}\n{}", self.name, lines.join("\n"))
   }

   pub(super) fn commands_title(&self) -> String {
      if !self.command_metavar.is_empty() {
         return self.command_metavar.clone();
      }

      let names: Vec<&str> = self.commands.iter().map(Self::last_name).collect();
      format!("{{{}}}", names.join(","))
   }

   /// The help page.
   pub fn help_page(&self) -> String {
      self.help_page_in(columns())
   }

   fn help_page_in(&self, width: usize) -> String {
      let entry = |argument: &'_ Argument| (argument.heading(), argument.help.clone());
      let inner = |command: &Self| (command.last_name().to_string(), command.help.clone());
      let mut positionals: Vec<(usize, (String, String))> = self
         .positionals()
         .map(|argument| (INDENT, entry(argument)))
         .collect();

      if !self.commands.is_empty() {
         positionals.push((INDENT, (self.commands_title(), String::new())));
         let listed = self.commands.iter().filter(|command| !command.help.is_empty());
         positionals.extend(listed.map(|command| (2 * INDENT, inner(command))));
      }

      let help = (INDENT, (HELP.join(", "), HELP_TEXT.to_string()));
      let options: Vec<_> = std::iter::once(help)
         .chain(self.options().map(|argument| (INDENT, entry(argument))))
         .collect();
      let longest = positionals.iter().chain(&options);
      let longest = longest.map(|(indent, (name, _))| indent + length(name)).max();
      let most = HELP_POSITION.min(width.saturating_sub(ROOM_FOR_HELP).max(2 * INDENT));
      let position = most.min(longest.unwrap_or_default() + MARGIN);
      let mut page = format!("{}\n", self.usage_in(width));

      if !self.description.is_empty() {
         let text = filled(&self.description, width.max(LEAST_HELP));
         page.push_str(&format!("\n{}\n", text.join("\n")));
      }

      for (title, entries) in [("positional arguments", positionals), ("options", options)] {
         if !entries.is_empty() {
            let entries: Vec<Entry> = entries
               .iter()
               .map(|(indent, (name, help))| Entry {
                  indent: *indent,
                  name: name.clone(),
                  help,
               })
               .collect();
            page.push_str(&format!("\n{title}:\n{}", entry_lines(&entries, position, width)));
         }
      }

      page
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   fn sample() -> Parser {
      let mut top = Parser::new("studio", "Draws maps.");
      let show = top.command("show", "draw one");
      show.argument("world").help("a world.json");
      let source = show.group(false);
      show.argument("--text").within(source);
      show
         .argument("--table")
         .exactly(2)
         .metavar("TABLE KEY")
         .help("a table's text")
         .within(source);
      show.argument("-o --output").required().metavar("PNG");
      show
         .argument("--a-long-option")
         .help("a help text that is so long that it does not fit one line of a narrow terminal");
      top
   }

   #[test]
   fn long_usages_are_wrapped() {
      let mut top = sample();
      let show = top.existing("show").expect("the command");
      let wanted = [
         "usage: studio show [-h] [--text TEXT |",
         "                   --table TABLE KEY]",
         "                   -o PNG",
         "                   [--a-long-option A_LONG_OPTION]",
         "                   world",
      ];
      assert_eq!(show.usage_in(40), wanted.join("\n"));
      assert_eq!(
         show.usage_in(200),
         "usage: studio show [-h] [--text TEXT | --table TABLE KEY] -o PNG [--a-long-option A_LONG_OPTION] world"
      );
   }

   #[test]
   fn help_texts_are_filled() {
      assert_eq!(
         filled("a well-known thing -- yes", 7),
         ["a well-", "known", "thing", "-- yes"]
      );
      assert_eq!(filled("abcdefghij", 4), ["abcd", "efgh", "ij"]);
      let page = sample().help_page_in(78);
      let wanted = "usage: studio [-h] {show} ...\n\nDraws maps.\n\npositional arguments:\n  {show}\n    show      \
                    draw one\n\noptions:\n  -h, --help  show this help message and exit\n";
      assert_eq!(page, wanted);
   }
}
