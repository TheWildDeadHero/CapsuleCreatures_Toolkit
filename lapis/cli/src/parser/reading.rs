//! Reads the words of a command line.

use super::*;

impl<'a> Reading<'a> {
   /// Reads as many positional arguments as the values from here on allow. Gives where it stopped.
   pub(super) fn take_values(
      &mut self,
      start: usize,
      arguments: &mut Arguments,
      extras: &mut Vec<String>,
   ) -> Result<usize, Stop> {
      let available = self.kinds[start..]
         .iter()
         .take_while(|kind| matches!(kind, Word::Value))
         .count();
      let lowest: Vec<usize> = self.left.iter().map(|argument| argument.count.lowest()).collect();

      // The most arguments whose least words are there; an inner command needs its name after them.
      let fits = |n: &usize| lowest[..*n].iter().sum::<usize>() <= available;
      let all = self.left.len();
      let count = (0..=all).rev().find(fits).unwrap_or(0);
      let takes_command = self.needs_command && lowest.iter().sum::<usize>() < available;
      let spare_command = usize::from(takes_command && count == all);
      let mut uses = Vec::with_capacity(count);
      let mut unused = available;

      for (i, argument) in self.left[..count].iter().enumerate() {
         let kept_for_rest: usize = lowest[i + 1..count].iter().sum::<usize>() + spare_command;
         uses.push(argument.count.highest().min(unused - kept_for_rest));
         unused -= uses[i];
      }

      // Arguments that would get nothing before an option wait for the words after it.
      if unused == 0 && start + available < self.kinds.len() {
         uses.truncate(uses.iter().rposition(|used| *used > 0).map_or(0, |last| last + 1));
      }

      let mut at = start;
      let taken: Vec<&Argument> = self.left.drain(..uses.len()).collect();

      for (argument, used) in taken.into_iter().zip(uses) {
         let words = self.words[at..at + used].to_vec();
         self.store(argument, words, arguments)?;
         at += used;
      }

      if takes_command && count == all {
         self.needs_command = false;
         let name = self.words[at].clone();
         let Some(command) = self
            .parser
            .commands
            .iter()
            .find(|command| command.last_name() == name)
         else {
            let names: Vec<String> = self
               .parser
               .commands
               .iter()
               .map(|c| repr_text(c.last_name()))
               .collect();
            let title = self.parser.commands_title();
            let problem = format!(
               "argument {title}: invalid choice: {} (choose from {})",
               repr_text(&name),
               names.join(", ")
            );
            return Err(self.stop(problem));
         };

         self.run = command
            .read(&self.words[at + 1..], arguments, extras)?
            .or(self.run.take());
         at = self.words.len();
      }

      Ok(at)
   }

   /// Reads an option and its words. Gives where it stopped.
   pub(super) fn take_option(
      &mut self,
      at: usize,
      arguments: &mut Arguments,
      extras: &mut Vec<String>,
   ) -> Result<usize, Stop> {
      let Some(kind) = self.kinds.get(at) else {
         return Ok(at);
      };
      let (argument, given) = match kind {
         Word::Value => return Ok(at),
         Word::Help => {
            return Err(Stop {
               text: self.parser.help_page(),
               status: 0,
            });
         }
         Word::Unknown => {
            extras.push(self.words[at].clone());
            return Ok(at + 1);
         }
         Word::Option(argument, given) => (*argument, given.clone()),
      };

      if let Some(given) = given {
         if argument.count == Count::Zero {
            let problem = argument.fault(format!("ignored explicit argument {}", repr_text(&given)));
            return Err(self.stop(problem));
         }

         self.store(argument, vec![given], arguments)?;
         return Ok(at + 1);
      }

      let start = at + 1;
      let available = self.kinds[start..]
         .iter()
         .take_while(|kind| matches!(kind, Word::Value))
         .count();

      if available < argument.count.lowest() {
         return Err(self.stop(argument.fault(argument.count.problem())));
      }

      let end = start + available.min(argument.count.highest());
      let words = self.words[start..end].to_vec();
      self.store(argument, words, arguments)?;
      Ok(end)
   }

   fn store(
      &mut self,
      argument: &'a Argument,
      words: Vec<String>,
      arguments: &mut Arguments,
   ) -> Result<(), Stop> {
      let is_positional = argument.names.is_empty();
      let is_absent = is_positional && words.is_empty() && !argument.required;

      if !is_absent {
         let rival = argument.group.and_then(|group| {
            self
               .seen
               .iter()
               .find(|seen| seen.group == Some(group) && !std::ptr::eq(**seen, argument))
         });

         if let Some(rival) = rival {
            let problem = argument.fault(format!("not allowed with argument {}", rival.title()));
            return Err(self.stop(problem));
         }

         self.seen.push(argument);
      }

      let mut checked = Vec::with_capacity(words.len());

      for word in &words {
         checked.push(argument.checked(word).map_err(|problem| self.stop(problem))?);
      }

      let value = if argument.count == Count::Zero {
         Some(Value::Flag(argument.sets))
      } else if argument.count.is_list() {
         if is_absent && argument.default.is_some() {
            None
         } else {
            Some(Value::Many(checked))
         }
      } else {
         checked.pop().map(Value::One)
      };

      match value {
         Some(value) if argument.repeats => {
            let words = match value {
               Value::One(word) => vec![word],
               Value::Many(words) => words,
               _ => Vec::new(),
            };

            match arguments.values.get_mut(&argument.dest) {
               Some(Value::Each(each)) => each.push(words),
               _ => {
                  arguments
                     .values
                     .insert(argument.dest.clone(), Value::Each(vec![words]));
               }
            }
         }
         Some(value) => {
            arguments.values.insert(argument.dest.clone(), value);
         }
         None => {}
      }

      Ok(())
   }

   pub(super) fn finish(self, arguments: &Arguments) -> Result<Option<Run>, Stop> {
      let _ = arguments;
      let is_seen = |argument: &Argument| self.seen.iter().any(|seen| std::ptr::eq(*seen, argument));
      let missing = self
         .parser
         .arguments
         .iter()
         .filter(|argument| argument.required && !is_seen(argument));
      let mut names: Vec<String> = missing.map(Argument::title).collect();

      if self.needs_command {
         names.push(self.parser.commands_title());
      }

      if !names.is_empty() {
         return Err(self.stop(format!(
            "the following arguments are required: {}",
            names.join(", ")
         )));
      }

      for (group, _) in self
         .parser
         .groups
         .iter()
         .enumerate()
         .filter(|(_, required)| **required)
      {
         if !self.seen.iter().any(|seen| seen.group == Some(group)) {
            let of_group = self
               .parser
               .arguments
               .iter()
               .filter(|argument| argument.group == Some(group));
            let names: Vec<String> = of_group.map(Argument::title).collect();
            return Err(self.stop(format!("one of the arguments {} is required", names.join(" "))));
         }
      }

      Ok(self.run)
   }
}
