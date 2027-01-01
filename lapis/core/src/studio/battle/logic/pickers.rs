//! What helps to write effect logic: the hooks a handler can answer, and reads and calls to put into an expression.

use super::effect_text::hook_text;
use crate::battle::BattleProject;
use crate::battle::effect_catalog::{
   FunctionRow, function_catalog, function_text, hook_catalog, reference_catalog,
};
use crate::battle::effect_lists::NameLists;
use crate::compilers::effects::format_id;
use crate::compilers::effects::references::{BATTLER_SUBJECTS, Reference};
use crate::json::plain;
use crate::studio::battle::{column, row};
use crate::studio::form::{Element, Input};

/// A handler's key and name, such as `on` and `switch_in`.
pub type Member = (&'static str, String);

const HOOK: &str = "hook";

const SUBJECT: &str = "read.subject";
const FIELD: &str = "read.field";
const ARGUMENT: &str = "read.argument";

/// The button that puts the read into the expression.
pub const INSERT_READ: &str = "read.insert";

const FUNCTION: &str = "call.function";
const COUNT: &str = "call.count";

/// The button that puts the call into the expression.
pub const INSERT_CALL: &str = "call.insert";

/// Shown where the catalog has no value.
const NO_VALUE: &str = "-";

/// What is read besides battlers, with the group of what it has.
const OTHER_SUBJECTS: [(&str, &str); 5] = [
   ("move", "move"),
   ("field", "field"),
   ("side(holder)", "side"),
   ("side(other)", "side"),
   (GLOBAL_SUBJECT, GLOBAL_GROUP),
];
const BATTLER_GROUP: &str = "battler";
const GLOBAL_GROUP: &str = "global";

/// Stands for reads that are of nothing in particular.
const GLOBAL_SUBJECT: &str = "(global)";

/// The kind of an argument that is a number.
const INDEX_ARGUMENT: &str = "index";

/// An argument that is a name of several lists, with them.
const HAS_ARGUMENT: (&str, [&str; 3]) = ("has", ["volatiles", "tags", "statuses"]);

/// A hook, a phase or a point.
struct Offer {
   member: Member,
   text: String,
   per_foe: bool,
}

/// Picks what a handler answers.
#[derive(Default)]
pub struct HookPicker {
   offers: Vec<Offer>,
   chosen: usize,
}

impl HookPicker {
   /// Offers what a kind of owner can answer; the choice stays when it is still there.
   pub fn fill(&mut self, project: &BattleProject, kind: Option<&str>) {
      let before = self.member();
      self.offers.clear();
      self.chosen = 0;

      if kind.is_some() {
         let hooks = hook_catalog(kind).unwrap_or_default();
         self.offers.extend(hooks.iter().map(|hook| Offer {
            member: (if hook.is_phase { "phase" } else { "on" }, hook.name.to_string()),
            text: hook_text(hook),
            per_foe: hook.per_foe,
         }));
         let points = project.point_catalog().into_iter();
         self.offers.extend(points.map(|point| {
            let sources: Vec<String> = point.sources.iter().map(plain).collect();
            let sources = if sources.is_empty() {
               NO_VALUE.to_string()
            } else {
               sources.join(", ")
            };
            let range = match point.range.as_slice() {
               [lowest, highest, ..] => format!("{}..{}", plain(lowest), plain(highest)),
               _ => NO_VALUE.to_string(),
            };
            let text = format!(
               "point {}: modifies the ruleset value, pure code\nholder: {}\nsources: {sources}\nrange: {range}\n\
                draws: none (pure)\nmay yield / ask: no",
               point.id, point.holder
            );
            Offer {
               member: ("point", point.name),
               text,
               per_foe: false,
            }
         }));
      }

      if let Some(member) = before {
         self.choose(&member);
      }
   }

   /// What is picked.
   pub fn member(&self) -> Option<Member> {
      self.offers.get(self.chosen).map(|offer| offer.member.clone())
   }

   /// Whether what is picked can run for each foe.
   pub fn takes_per_foe(&self) -> bool {
      self.offers.get(self.chosen).is_some_and(|offer| offer.per_foe)
   }

   /// Shows a member, if it is offered.
   pub fn choose(&mut self, member: &Member) {
      let found = self.offers.iter().position(|offer| offer.member == *member);
      self.chosen = found.unwrap_or(self.chosen);
   }

   /// The choice and what the catalog says of it.
   pub fn form(&self) -> Vec<Element> {
      let label = |(key, name): &Member| {
         if *key == "phase" {
            name.clone()
         } else {
            format!("{key} {name}")
         }
      };
      let options = self.offers.iter().enumerate();
      let options = options.map(|(at, offer)| (at.to_string(), label(&offer.member)));
      let value = if self.offers.is_empty() {
         String::new()
      } else {
         self.chosen.to_string()
      };
      let text = self.offers.get(self.chosen).map_or("", |offer| &offer.text);
      vec![
         Element::choice(HOOK, "", value, options)
            .with_tip("The hook, move phase or ruleset point the handler runs on"),
         Element::note("hook_text", text),
      ]
   }

   /// Takes what the user did with one of its elements. Tells whether it was one.
   pub fn input(&mut self, id: &str, input: &Input) -> bool {
      if id == HOOK {
         self.chosen = input.text().and_then(|at| at.parse().ok()).unwrap_or(self.chosen);
      }

      id == HOOK
   }
}

/// Builds a read of a subject's field.
#[derive(Default)]
pub struct ReadPicker {
   subject: usize,
   field: usize,
   argument: String,
   lists: NameLists,
}

/// Everything that can be read, with its group.
fn subjects() -> Vec<(&'static str, &'static str)> {
   let battlers = BATTLER_SUBJECTS.iter().map(|subject| (*subject, BATTLER_GROUP));
   battlers.chain(OTHER_SUBJECTS).collect()
}

fn fields_of(group: &str) -> &'static [Reference] {
   let found = reference_catalog().into_iter().find(|(own, _)| *own == group);
   found.map_or(&[], |(_, fields)| fields)
}

impl ReadPicker {
   /// Takes the battle's names.
   pub fn set_lists(&mut self, lists: NameLists) {
      self.lists = lists;
      self.fit_argument();
   }

   fn subject(&self) -> (&'static str, &'static str) {
      let subjects = subjects();
      subjects.get(self.subject).copied().unwrap_or(subjects[0])
   }

   fn field(&self) -> Option<&'static Reference> {
      fields_of(self.subject().1).get(self.field)
   }

   /// What the field's argument can be.
   fn arguments(&self) -> Vec<String> {
      let Some(kind) = self.field().and_then(|field| field.argument) else {
         return Vec::new();
      };

      if kind == INDEX_ARGUMENT {
         return ["0", "1"].map(str::to_string).to_vec();
      }

      let lists: &[&str] = if kind == HAS_ARGUMENT.0 {
         &HAS_ARGUMENT.1
      } else {
         &[kind]
      };
      let mut names: Vec<String> = Vec::new();

      for name in lists.iter().filter_map(|list| self.lists.get(*list)).flatten() {
         if !names.contains(name) {
            names.push(name.clone());
         }
      }

      names
   }

   fn fit_argument(&mut self) {
      let arguments = self.arguments();

      if !arguments.contains(&self.argument) {
         self.argument = arguments.into_iter().next().unwrap_or_default();
      }
   }

   /// The read, such as "holder.stat(atk)".
   pub fn text(&self) -> String {
      let Some(field) = self.field() else {
         return String::new();
      };
      let (subject, group) = self.subject();
      let head = if group == GLOBAL_GROUP {
         field.name.to_string()
      } else {
         format!("{subject}.{}", field.name)
      };

      match (field.argument, self.argument.trim()) {
         (None, _) => head,
         (Some(_), "") => format!("{head}()"),
         (Some(_), argument) => format!("{head}({})", format_id(argument)),
      }
   }

   /// Everything it shows.
   pub fn form(&self, is_usable: bool) -> Element {
      let subjects = subjects().into_iter().enumerate();
      let fields = fields_of(self.subject().1).iter().enumerate();
      let fields = fields.map(|(at, own)| (at.to_string(), format!("{}  ({})", own.name, own.kind)));
      let has_argument = self.field().is_some_and(|field| field.argument.is_some());
      let choices = row(
         "read.choices",
         vec![
            Element::choice(
               SUBJECT,
               "",
               self.subject.to_string(),
               subjects.map(|(at, (subject, _))| (at.to_string(), subject)),
            ),
            Element::choice(FIELD, "", self.field.to_string(), fields),
            Element::line(ARGUMENT, "", &self.argument)
               .suggesting(self.arguments())
               .when(has_argument),
         ],
      );
      let insert = Element::button(
         INSERT_READ,
         "Insert read",
         "Insert this read into the expression field being edited",
      );
      let result = row(
         "read.result",
         vec![Element::text("read.text", self.text()), insert.when(is_usable)],
      );
      Element::section(
         "read",
         "Values: read a subject's field",
         true,
         vec![choices, result],
      )
   }

   /// Takes what the user did with one of its elements. Tells whether it was one.
   pub fn input(&mut self, id: &str, input: &Input) -> bool {
      let place = input.text().and_then(|at| at.parse().ok());

      match id {
         SUBJECT => {
            self.subject = place.unwrap_or(self.subject);
            self.field = 0;
            self.argument.clear();
         }
         FIELD => {
            self.field = place.unwrap_or(self.field);
            self.argument.clear();
         }
         ARGUMENT => {
            self.argument = input.text().unwrap_or_default().to_string();
            return true;
         }
         _ => return false,
      }

      self.fit_argument();
      true
   }
}

/// Builds a call of a function.
pub struct CallPicker {
   functions: Vec<FunctionRow>,
   chosen: usize,
   count: usize,
}

impl Default for CallPicker {
   fn default() -> Self {
      let functions = function_catalog();
      let count = functions.first().map_or(0, |function| function.least);
      Self {
         functions,
         chosen: 0,
         count,
      }
   }
}

impl CallPicker {
   /// The call, such as "odds(1, 2, user)".
   pub fn text(&self) -> String {
      let function = self.functions.get(self.chosen);
      let text = function.and_then(|function| function_text(function.name, self.count, &[]).ok());
      text.unwrap_or_default()
   }

   /// Everything it shows.
   pub fn form(&self, is_usable: bool) -> Element {
      let signatures = self.functions.iter().enumerate();
      let options = signatures.map(|(at, function)| (at.to_string(), function.signature.clone()));
      let function = self.functions.get(self.chosen);
      let (least, most) = function.map_or((0, 0), |function| (function.least as i64, function.most as i64));
      let help = function.map_or(String::new(), |function| {
         if function.help.is_empty() {
            function.signature.clone()
         } else {
            format!("{}: {}", function.signature, function.help)
         }
      });
      let count_tip = "Arguments: odds(n, m) runs user on target; a third names the battler it is by, a fourth the \
                       battler it is on";
      let count = Element::number(COUNT, "Arguments", self.count as i64, least, most);
      let insert = Element::button(
         INSERT_CALL,
         "Insert call",
         "Insert this call into the expression field being edited",
      );
      Element::section(
         "call",
         "Values: call a function",
         true,
         vec![
            row(
               "call.choices",
               vec![
                  Element::choice(FUNCTION, "", self.chosen.to_string(), options),
                  count.with_tip(count_tip).when(most > least),
               ],
            ),
            Element::note("call.help", help),
            row(
               "call.result",
               vec![Element::text("call.text", self.text()), insert.when(is_usable)],
            ),
         ],
      )
   }

   /// Takes what the user did with one of its elements. Tells whether it was one.
   pub fn input(&mut self, id: &str, input: &Input) -> bool {
      match id {
         FUNCTION => {
            self.chosen = input.text().and_then(|at| at.parse().ok()).unwrap_or(self.chosen);
            self.count = self
               .functions
               .get(self.chosen)
               .map_or(0, |function| function.least);
         }
         COUNT => {
            let given = input.number().and_then(|count| usize::try_from(count).ok());
            let limits = self.functions.get(self.chosen);

            if let Some((count, limits)) = given.zip(limits) {
               self.count = count.clamp(limits.least, limits.most);
            }
         }
         _ => return false,
      }

      true
   }
}

/// A group of elements with a title.
pub fn titled(id: &str, title: &str, elements: Vec<Element>) -> Element {
   Element::section(id, title, true, vec![column(&format!("{id}.parts"), elements)])
}
