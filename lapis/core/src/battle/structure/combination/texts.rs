//! The combination methods as text, and their parts from text.

use super::{
   AFTERWARDS_KEY, DELIVERY_KEY, EGGS_KEY, LABEL_KEY, LEVEL_KEY, MESSAGES_KEY, MOVES_KEY, REQUIRES_KEY,
   ROLE_KEY, VALUE_KEY, VALUE_KEYS, lists_of, offers_results, rule_kind, rules_of, slots_of, sources_of,
   tables_of, takes_from_boxes,
};
use crate::battle::project::BattleProject;
use crate::battle::structure::calls::number_or_name;
use crate::battle::structure::{comma_words, listed};
use crate::compilers::battle::combine::{
   AFTERWARDS, CHOOSERS, DEFAULT_LEVEL, DEFAULT_OUT_OF, DELIVERIES, HELD_KEY, ITEM_KEY, LIST_NAMES,
   OWN_NAMES, QUANTITY_KEY, RESULT_CHOOSER_KEY, WEIGHT_KEY, is_item_slot,
};
use crate::error::Outcome;
use crate::json::{Json, plain};

/// The parts of a pick as texts give them after its condition.
const PICK_PARTS: [&str; 3] = ["order", "choose", "else"];

/// A value as texts show it; "None" when it is missing.
fn shown(holder: &Json, key: &str) -> String {
   holder.get(key).map_or("None".to_string(), plain)
}

/// A value, or its usual one.
fn or_usual(holder: &Json, key: &str, usual: &str) -> String {
   holder.get(key).map_or(usual.to_string(), plain)
}

fn is_set(holder: &Json, key: &str) -> bool {
   holder.get(key).is_some_and(Json::is_true)
}

/// What an item slot takes: its items or "any"; nothing for a creature's slot.
pub(super) fn slot_items(slot: &Json) -> Vec<String> {
   match slot.get(ITEM_KEY) {
      None | Some(Json::Null) => Vec::new(),
      Some(Json::Array(items)) => items.iter().map(plain).collect(),
      Some(item) => vec![plain(item)],
   }
}

/// What an item slot takes, as [`parse_items`] reads it.
pub fn items_text(slot: &Json) -> String {
   slot_items(slot).join(", ")
}

/// One name, or a list of several; nothing without any.
fn one_or_more(names: Vec<String>, is_one: impl FnOnce(&str) -> bool) -> Option<Json> {
   match names.as_slice() {
      [] => None,
      [name] if is_one(name) => Some(name.as_str().into()),
      _ => Some(Json::array(names)),
   }
}

/// The items of a slot from names between commas; nothing for a creature.
pub fn parse_items(text: &str) -> Option<Json> {
   one_or_more(comma_words(text), |_| true)
}

/// What the entries of a list are called, from a word of [`LIST_NAMES`] or from names between commas.
pub fn parse_names(text: &str) -> Option<Json> {
   let is_word = |name: &str| name != OWN_NAMES && LIST_NAMES.contains(&name);
   one_or_more(comma_words(text), is_word)
}

/// What the entries of a list are called, as [`parse_names`] reads it.
pub fn names_text(names: Option<&Json>) -> String {
   match names {
      None | Some(Json::Null) => String::new(),
      Some(Json::Array(names)) => {
         let names: Vec<String> = names.iter().map(plain).collect();
         names.join(", ")
      }
      Some(word) => plain(word),
   }
}

/// The inputs of a recipe from text: a species, `any`, `FIELD=VALUE`, `type=TYPE`, `item=ITEM` or `when=EXPRESSION`
/// between commas. A comma inside brackets belongs to its expression.
pub fn parse_matchers(text: &str) -> Vec<Json> {
   let mut depth = 0;
   let parts = text.split(|c: char| {
      match c {
         '(' => depth += 1,
         ')' => depth -= 1,
         _ => {}
      }

      c == ',' && depth == 0
   });
   let matcher = |part: &str| match part.split_once('=') {
      Some((key, value)) => Json::object([(key.trim(), number_or_name(value.trim()))]),
      None => part.into(),
   };
   let parts = parts.map(str::trim).filter(|part| !part.is_empty());
   parts.map(matcher).collect()
}

/// A slot as a line.
fn slot_text(slot: &Json) -> String {
   let mut text = shown(slot, ROLE_KEY);

   if is_item_slot(slot) {
      let quantity = or_usual(slot, QUANTITY_KEY, "1");
      text += &format!(" takes {quantity} of {}", items_text(slot));
   }

   if slot.has(REQUIRES_KEY) {
      text += &format!(" requires {}", shown(slot, REQUIRES_KEY));
   }

   if slot.has(AFTERWARDS_KEY) {
      text += &format!(", {}", shown(slot, AFTERWARDS_KEY));
   }

   text
}

/// A rule's chance, such as "30 in 100"; empty without one.
pub fn chance_text(rule: &Json) -> String {
   match rule.get("chance").filter(|chance| chance.as_object().is_some()) {
      Some(chance) => {
         let out_of = or_usual(chance, "out_of", &DEFAULT_OUT_OF.to_string());
         format!("{} in {out_of}", shown(chance, VALUE_KEY))
      }
      None => String::new(),
   }
}

/// A result rule as a line.
pub fn rule_text(rule: &Json) -> String {
   let mut more = String::new();

   if let Some(when) = rule.text("when") {
      more += &format!(" when {when}");
   }

   let chance = chance_text(rule);

   if !chance.is_empty() {
      more += &format!(" chance {chance}");
   }

   if rule.has(WEIGHT_KEY) {
      more += &format!(" weight {}", shown(rule, WEIGHT_KEY));
   }

   match rule_kind(rule) {
      "recipe" => {
         let input = |input: &Json| match input.as_object() {
            Some(parts) => {
               let parts = parts.iter().map(|(key, value)| format!("{key} {}", plain(value)));
               parts.collect::<Vec<_>>().join(", ")
            }
            None => plain(input),
         };
         let inputs: Vec<String> = rule.entries("recipe").iter().map(input).collect();
         format!("recipe {} -> {}{more}", inputs.join(" + "), shown(rule, "result"))
      }
      "table" => {
         let parts: Vec<String> = match rule.get("pick") {
            Some(Json::Text(condition)) => vec![format!("where {condition}")],
            Some(pick) => {
               let keys = ["where"].into_iter().chain(PICK_PARTS);
               let keys = keys.filter(|key| pick.has(key));
               keys.map(|key| format!("{key} {}", shown(pick, key))).collect()
            }
            None => Vec::new(),
         };
         let pick = if parts.is_empty() {
            String::new()
         } else {
            format!(" pick {}", parts.join(", "))
         };
         format!("table {}{pick}{more}", shown(rule, "table"))
      }
      "expression" => format!("expression {}{more}", shown(rule, "expression")),
      _ => format!("(broken rule){more}"),
   }
}

/// A list of a method as a line.
pub fn list_text(list: &Json) -> String {
   let mut text = shown(list, ROLE_KEY);

   if list.has("amounts") {
      text += &format!(" with {}", shown(list, "amounts"));
   }

   if list.has("entries") {
      text += &format!(" ({})", shown(list, "entries"));
   }

   text += &format!(
      ": {} picks {}",
      or_usual(list, "chooser", CHOOSERS[0]),
      or_usual(list, "limit", "as many as fit")
   );

   if list.has("from") {
      text += &format!(" from {}", shown(list, "from"));
   }

   if list.has("amount") {
      text += &format!(", amount {}", shown(list, "amount"));
   }

   if list.get("fill").is_some_and(|fill| !fill.is_true()) {
      text += ", its own emptied";
   }

   if list.has("names") {
      text += &format!(", named {}", names_text(list.get("names")));
   }

   text
}

/// The moves of a method as a line.
fn moves_text(method: &Json) -> String {
   let source = |source: &Json| {
      let mut text = shown(source, "kind");

      if is_set(source, "limit") {
         text += &format!(" (limit {})", shown(source, "limit"));
      }

      if source.has("on") && !is_set(source, "on") {
         text += " off";
      }

      if is_set(source, "all") {
         text += " all";
      }

      if is_set(source, "from") {
         text += &format!(" from {}", shown(source, "from"));
      }

      text
   };
   let sources: Vec<String> = sources_of(method).into_iter().map(source).collect();
   let sources = if sources.is_empty() {
      "the result keeps its own".to_string()
   } else {
      sources.join(", ")
   };
   let none = Json::object([]);
   let moves = method.get(MOVES_KEY).unwrap_or(&none);
   let push = if is_set(moves, "push") {
      ", pushed after its own"
   } else {
      ""
   };
   format!(
      "moves: {sources}; chooser {}, limit {}, fill {}{push}",
      or_usual(moves, "chooser", CHOOSERS[0]),
      or_usual(moves, "limit", "move slots"),
      or_usual(moves, "fill", &plain(&true.into()))
   )
}

fn table_lines(name: &str, table: &Json) -> Vec<String> {
   let cells = table.entries("cells");
   let title = format!(
      "  table {name}: key {}, {} cells",
      shown(table, "key"),
      cells.len()
   );
   let cell = |cell: &Json| match cell.as_array().map(Vec::as_slice) {
      Some([a, b, group]) => format!("    {} x {} -> {}", plain(a), plain(b), plain(group)),
      _ => format!("    {}", plain(cell)),
   };
   std::iter::once(title).chain(cells.iter().map(cell)).collect()
}

impl BattleProject {
   /// Every combination method as a line.
   pub fn combine_method_lines(&self) -> Outcome<Vec<String>> {
      let line = |method: &Json| {
         let row = self.combine_method_row(method);
         let users = self.combine_method_users(&row.name)?;
         let users = if users.is_empty() {
            "nobody".to_string()
         } else {
            users.join(", ")
         };
         let count = if row.least == row.most {
            row.least.to_string()
         } else {
            format!("{}-{}", row.least, row.most)
         };
         Ok(format!(
            "{} ({}): {}, {count} inputs ({}), {} rules, tables {}, {}, delivery {}; used by {users}",
            row.name,
            row.label,
            row.kind,
            row.roles.join(", "),
            row.rules,
            listed(&row.tables),
            row.afterwards,
            row.delivery
         ))
      };
      self.combine_methods().iter().map(line).collect()
   }

   /// A combination method in full.
   pub fn combine_method_text(&self, name: &str) -> Outcome<Vec<String>> {
      let method = self.combine_method(name)?;
      let row = self.combine_method_row(&method);
      let mut lines = vec![format!(
         "{name} ({}): {}, inputs {}-{}",
         or_usual(&method, LABEL_KEY, name),
         row.kind,
         row.least,
         row.most
      )];

      for (place, slot) in slots_of(&method).into_iter().enumerate() {
         lines.push(format!("  slot {place} {}", slot_text(slot)));
      }

      for key in VALUE_KEYS {
         if let Some(value) = method.get(key).filter(|value| value.as_object().is_some()) {
            lines.push(format!("  {key} {}", shown(value, VALUE_KEY)));
         }
      }

      for (name, table) in tables_of(&method) {
         lines.extend(table_lines(name, table));
      }

      for (place, rule) in rules_of(&method).into_iter().enumerate() {
         lines.push(format!("  rule {place}: {}", rule_text(rule)));
      }

      if method.has(RESULT_CHOOSER_KEY) {
         lines.push(if offers_results(&method) {
            format!(
               "  results: every match, picked by {}",
               shown(&method, RESULT_CHOOSER_KEY)
            )
         } else {
            "  results: the first match".to_string()
         });
      }

      lines.push(format!("  level {}", or_usual(&method, LEVEL_KEY, DEFAULT_LEVEL)));
      lines.push(format!("  {}", moves_text(&method)));
      let lists = lists_of(&method).into_iter();
      lines.extend(lists.map(|list| format!("  list {}", list_text(list))));

      if method.has(HELD_KEY) {
         lines.push(format!("  held items {}", shown(&method, HELD_KEY)));
      }

      let eggs = if is_set(&method, EGGS_KEY) {
         "allowed"
      } else {
         "refused"
      };
      let boxes = if takes_from_boxes(&method) {
         ", inputs from the boxes"
      } else {
         ""
      };
      lines.push(format!(
         "  afterwards {}, delivery {}, eggs {eggs}{boxes}",
         or_usual(&method, AFTERWARDS_KEY, AFTERWARDS[0]),
         or_usual(&method, DELIVERY_KEY, DELIVERIES[0])
      ));
      let messages = method.get(MESSAGES_KEY).and_then(Json::as_object);
      let messages = messages.into_iter().flatten();
      let messages = messages.map(|(moment, key)| format!("{moment} {}", plain(key)));
      let messages: Vec<String> = messages.collect();
      lines.push(format!("  messages: {}", listed(&messages)));
      Ok(lines)
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn commas_inside_brackets_stay() {
      let matchers = parse_matchers("Aro, any, when=min(level, 5) > 2, size=3,, type = Fire");
      let text: Vec<String> = matchers.iter().map(plain).collect();
      assert_eq!(
         text,
         [
            "Aro",
            "any",
            "{'when': 'min(level, 5) > 2'}",
            "{'size': 3}",
            "{'type': 'Fire'}"
         ]
      );
   }

   #[test]
   fn names_are_a_word_or_a_list() {
      assert_eq!(parse_names(" moves "), Some("moves".into()));
      assert_eq!(parse_names("texts"), Some(Json::array(["texts"])));
      assert_eq!(parse_names(" , "), None);
      assert_eq!(names_text(parse_names("a, b").as_ref()), "a, b");
   }
}
