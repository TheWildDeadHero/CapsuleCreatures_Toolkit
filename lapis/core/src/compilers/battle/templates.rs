//! The effect logic a condition's own keys stand for, as source text.

use super::common::{is_true, number, pair_of, part};
use super::conditions::COUNTS;
use crate::json::{Json, Layout};

/// The binary places of a residual damage's share.
const SHARE_SHIFT: i64 = 8;

/// The indent of generated logic.
const INDENT: &str = "   ";

/// The texts that side and field conditions show themselves.
pub const CONDITION_TEXT_SLOTS: [&str; 3] = ["start", "already", "end"];

/// A name between quotes, as effect logic writes it.
pub fn quoted(name: &str) -> String {
   let layout = Layout {
      indent: None,
      ascii: true,
   };
   layout.format(&name.into())
}

fn owner_block(kind: &str, name: &str, handlers: &[String]) -> String {
   if handlers.is_empty() {
      return String::new();
   }

   let lines: Vec<String> = handlers
      .iter()
      .map(|handler| format!("{INDENT}{handler}"))
      .collect();
   format!("{kind} {} {{\n{}\n}}\n", quoted(name), lines.join("\n"))
}

/// Alternatives in order; one without a condition ends them.
fn branches(parts: &[(Option<String>, String)]) -> String {
   let mut out: Vec<String> = Vec::new();

   for (index, (condition, body)) in parts.iter().enumerate() {
      match condition {
         None if index == 0 => out.push(body.clone()),
         None => out.push(format!("else {{ {body} }}")),
         Some(condition) => {
            let word = if index == 0 { "if" } else { "else if" };
            out.push(format!("{word} {condition} {{ {body} }}"));
         }
      }

      if condition.is_none() {
         break;
      }
   }

   out.join(" ")
}

fn type_test(types: &[Json]) -> String {
   let tests: Vec<String> = types
      .iter()
      .filter_map(Json::as_text)
      .map(|name| format!("holder.has_type({})", quoted(name)))
      .collect();
   tests.join(" or ")
}

fn odds_test((count, of): (i64, i64)) -> Option<String> {
   (count < of).then(|| format!("chance({count}, {of})"))
}

/// The logic of a status's own keys.
pub fn status_template(name: &str, status: &Json) -> String {
   let template = part(status, "template");
   let mut handlers = Vec::new();
   let immune = template.entries("immune");

   if !immune.is_empty() {
      handlers.push(format!("on try_start when {} {{ immune; }}", type_test(immune)));
   }

   let (shortest, longest) = pair_of(part(template, "turns"));

   if longest > 0 {
      handlers.push(format!(
         "on start {{ holder.status_counter = between({shortest}, {longest}); }}"
      ));
   }

   let turns = before_move(template, longest > 0);

   if !turns.is_empty() {
      handlers.push(format!("on before_move {{ {} }}", branches(&turns)));
   }

   if let Some(thaw) = template.text("thaw_type") {
      handlers.push(format!(
         "on damaging_hit when move.type == {} {{ cure holder; }}",
         quoted(thaw)
      ));
   }

   let residual = number(template, "residual");
   let cap = number(template, "escalation_cap");

   if residual > 0 {
      let (grow, share) = if cap > 0 {
         (
            format!("holder.status_aux = min(holder.status_aux + 1, {cap}); "),
            " * holder.status_aux",
         )
      } else {
         (String::new(), "")
      };
      handlers.push(format!(
         "on residual {{ {grow}text residual; damage_hp holder max(1, holder.max_hp * {residual}{share} >> \
          {SHARE_SHIFT}); }}"
      ));
   }

   let mut leave = Vec::new();

   if cap > 0 {
      leave.push("holder.status_aux = 0;");
   }

   if is_true(template, "cured_on_switch") {
      leave.push("cure holder quiet;");
   }

   if !leave.is_empty() {
      handlers.push(format!("on switch_out {{ {} }}", leave.join(" ")));
   }

   owner_block("status", name, &handlers)
}

/// What a status does before a move: it is cured, or the turn is lost.
fn before_move(template: &Json, has_turns: bool) -> Vec<(Option<String>, String)> {
   let mut parts = Vec::new();

   if let Some(flag) = template.text("thaw_flag") {
      parts.push((
         Some(format!("move.has({})", quoted(flag))),
         "cure holder;".to_string(),
      ));
   }

   if has_turns {
      let body = "if holder.status_counter > 0 { holder.status_counter -= 1; } if holder.status_counter == 0 { cure \
                  holder; } else { text skip; stop; }";
      parts.push((None, body.to_string()));
      return parts;
   }

   for (key, body) in [("cure", "cure holder;"), ("skip", "text skip; stop;")] {
      let odds = pair_of(part(template, key));

      if odds.0 == 0 {
         continue;
      }

      parts.push((odds_test(odds), body.to_string()));

      if odds.0 >= odds.1 {
         break;
      }
   }

   parts
}

/// The logic of a weather's own keys.
pub fn weather_template(name: &str, weather: &Json) -> String {
   let template = part(weather, "template");
   let residual = number(template, "residual");
   let immune = template.entries("immune");

   if residual == 0 {
      return String::new();
   }

   let when = if immune.is_empty() {
      String::new()
   } else {
      format!(" when not ({})", type_test(immune))
   };
   let handler = format!(
      "on field_residual{when} {{ text hurts; damage_hp holder max(1, holder.max_hp * {residual} >> {SHARE_SHIFT}); }}"
   );
   owner_block("weather", name, &[handler])
}

/// The statement that shows a condition's text, when it has one.
fn show(texts: &Json, slot: &str) -> Option<String> {
   match texts.list(slot)?.as_slice() {
      [Json::Text(kind), Json::Text(name)] if kind == "message" => {
         Some(format!("say {} at holder;", quoted(name)))
      }
      _ => Some(format!("text {};", quoted(slot))),
   }
}

/// The logic of a volatile status's own keys.
pub fn volatile_template(name: &str, volatile: &Json) -> String {
   let template = part(volatile, "template");
   let texts = part(volatile, "texts");
   let own = quoted(name);
   let counter = format!("holder.counter({own})");
   let mut handlers = Vec::new();
   let chain = part(template, "chain");

   if !chain.is_null() {
      let (denominator, cap) = (number(chain, "den"), number(chain, "cap"));
      let table: Vec<String> = (1..=cap as u32)
         .map(|step| denominator.pow(step).to_string())
         .collect();
      let roll = format!(
         "let n = {counter}; if n > 0 and not chance(1, pick(n - 1, {})) {{ {counter} = 0; fail; }} {counter} = min(n \
          + 1, {cap});",
         table.join(", ")
      );
      handlers.push(format!("on try_start {{ {roll} }}"));
      handlers.push(format!("on already {{ {roll} }}"));

      if let Some(kept) = chain.text("kept_by") {
         handlers.push(format!(
            "on before_move when not move.has({}) {{ {counter} = 0; }}",
            quoted(kept)
         ));
      }
   }

   let rolled = template.given("rolled").map(pair_of);
   let mut start = Vec::new();

   if let Some((low, high)) = rolled {
      start.push(format!(
         "if value > 0 {{ {counter} = value; }} else {{ {counter} = between({low}, {high}); }}"
      ));
   }

   start.extend(show(texts, "start"));

   if !start.is_empty() {
      handlers.push(format!("on start {{ {} }}", start.join(" ")));
   }

   for slot in ["already", "end"] {
      if let Some(shown) = show(texts, slot) {
         handlers.push(format!("on {slot} {{ {shown} }}"));
      }
   }

   if rolled.is_some() {
      let hook = if template.text("counts") == Some(COUNTS[0]) {
         "before_move"
      } else {
         "residual"
      };
      handlers.push(format!(
         "on {hook} {{ if {counter} == 0 {{ vol_off holder {own}; }} else {{ {counter} -= 1; }} }}"
      ));
   }

   if let Some(skip) = template.given("skip").map(pair_of) {
      let mut tests = Vec::new();

      if rolled.is_some() {
         tests.push(format!("holder.has({own})"));
      }

      tests.extend(odds_test(skip));
      let when = if tests.is_empty() {
         String::new()
      } else {
         format!(" when {}", tests.join(" and "))
      };
      handlers.push(format!(
         "on before_move{when} {{ {} stop; }}",
         show(texts, "skip").unwrap_or_default()
      ));
   }

   owner_block("volatile", name, &handlers)
}

/// The logic of a side or field condition's own keys: its texts.
pub fn condition_template(kind: &str, name: &str, condition: &Json) -> String {
   let texts = part(condition, "texts");
   let handlers: Vec<String> = CONDITION_TEXT_SLOTS
      .into_iter()
      .filter_map(|slot| Some(format!("on {slot} {{ {} }}", show(texts, slot)?)))
      .collect();
   owner_block(kind, name, &handlers)
}
