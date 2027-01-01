//! The rules that name a method's result.

use super::{CombinationPanel, given, list_buttons, tab, text_of};
use crate::battle::Kind;
use crate::battle::structure::combination::{
   DEFAULT_WEIGHT, VALUE_KEY, offers_results, parse_matchers, result_chooser_of, rule_kind, rule_text,
   rules_of,
};
use crate::compilers::battle::combine::{
   DEFAULT_OUT_OF, EVERY, MAX_OUT_OF, ORDER_INDEX, PICK_CHOICES, PICK_ELSE, RESULT_CHOOSER_KEY,
   RESULT_CHOOSERS, RULE_KINDS, WEIGHT_KEY,
};
use crate::json::Json;
use crate::studio::battle::{choice_of, row};
use crate::studio::form::{Element, Input, Row};
use crate::studio::page::{Answer, Ask};

const RULES: &str = "rules";

/// The label of every change of a rule.
const RULE_LABEL: &str = "Combination rule";

const WHEN: &str = "rule.when";
const CHANCE: &str = "rule.chance";
const OUT_OF: &str = "rule.out_of";
const WEIGHT: &str = "rule.weight";

/// The parts of a table rule's pick: their keys, which are also the ends of their ids.
const PICK_PARTS: [&str; 4] = ["where", "order", "choose", "else"];

/// What the ids of a pick's parts start with.
const PICK_PREFIX: &str = "pick.";

/// The questions for a new rule of each kind.
const ADD_RULES: [&str; 3] = ["rule.add.recipe", "rule.add.table", "rule.add.expression"];

/// The result of a new recipe in its question.
const GIVES: &str = "gives";

const CHOOSER_TIP: &str = "first: the first rule that matches gives the result; player: a menu of every match; \
                           random: a draw by weight; best: the highest weight";

/// The parts of a rule's pick as the page shows them.
fn pick_of(rule: Option<&Json>) -> [String; 4] {
   let pick = rule.and_then(|rule| rule.get("pick"));
   let usual = ["", "", PICK_CHOICES[0], PICK_ELSE[0]];

   if let Some(Json::Text(wanted)) = pick {
      return [wanted, usual[1], usual[2], usual[3]].map(str::to_string);
   }

   let mut parts = usual.map(str::to_string);

   for (part, key) in parts.iter_mut().zip(PICK_PARTS) {
      if let Some(value) = pick.and_then(|pick| pick.get(key)) {
         *part = crate::json::plain(value);
      }
   }

   parts
}

impl CombinationPanel {
   /// Keeps the chosen rule's place among the rules there are.
   pub(super) fn follow_rule(&mut self) {
      let count = self.method.as_ref().map_or(0, |(_, shown)| shown.rules);
      self.rule = self.rule.min(count.saturating_sub(1));
   }

   pub(super) fn rules_tab(&self, method: &Json) -> Element {
      let rules = rules_of(method);
      let rule = rules.get(self.rule).copied();
      let shown = |(at, rule): (usize, &&Json)| {
         let text = format!("{at}: {}", rule_text(rule));
         Row::new(at.to_string(), [text])
      };
      let rows = rules.iter().enumerate().map(shown).collect();
      let chosen = rule.map(|_| self.rule.to_string()).unwrap_or_default();
      let [add_recipe, add_table, add_expression] = ADD_RULES;
      let has_tables = self.table.is_some();
      let mut buttons = vec![
         Element::button(
            add_recipe,
            "Recipe...",
            "Inputs (species, any, FIELD=VALUE, type=TYPE, item=ITEM, when=CONDITION) give a species",
         ),
         Element::button(add_table, "Table...", "A table's group, a member picked").when(has_tables),
         Element::button(add_expression, "Expression...", "A species index expression"),
      ];
      buttons.extend(list_buttons("rule", "", rules.len(), rule.is_some()));
      let mut elements = vec![
         choice_of(
            RESULT_CHOOSER_KEY,
            "Results",
            &result_chooser_of(method),
            RESULT_CHOOSERS,
         )
         .with_tip(CHOOSER_TIP),
         Element::rows(RULES, chosen, rows).growing(),
         row("rule.buttons", buttons),
      ];
      elements.extend(self.rule_form(rule, offers_results(method)));
      tab("rules.page", "Rules", elements)
   }

   fn rule_form(&self, rule: Option<&Json>, offers: bool) -> Vec<Element> {
      let is_there = rule.is_some();
      let chance = rule.and_then(|rule| rule.get("chance"));
      let chance = chance.filter(|chance| chance.as_object().is_some_and(|parts| !parts.is_empty()));
      let out_of = chance.and_then(|chance| chance.integer("out_of"));
      let text = |key: &str| rule.map(|rule| text_of(rule, key)).unwrap_or_default();
      let value = chance.map(|chance| text_of(chance, VALUE_KEY));
      let is_table = rule.is_some_and(|rule| rule_kind(rule) == RULE_KINDS[1]);
      let [wanted, order, choose, fallback] = pick_of(rule.filter(|_| is_table));
      let pick_choices = PICK_CHOICES
         .into_iter()
         .filter(|choice| offers || *choice != EVERY);
      let [where_id, order_id, choose_id, else_id] = PICK_PARTS.map(|part| format!("{PICK_PREFIX}{part}"));
      vec![
         Element::line(WHEN, "When", text("when"))
            .with_hint("(always)")
            .when(is_there),
         Element::line(CHANCE, "Chance", value.unwrap_or_default())
            .with_hint("(always)")
            .when(is_there),
         Element::number(OUT_OF, "Out of", out_of.unwrap_or(DEFAULT_OUT_OF), 1, MAX_OUT_OF)
            .when(chance.is_some()),
         Element::line(WEIGHT, "Weight", text(WEIGHT_KEY))
            .with_hint(format!("({DEFAULT_WEIGHT}) e.g. 3, result.level"))
            .with_tip("How much the rule counts when a draw or the highest weight picks (0: it is left out)")
            .when(is_there && offers),
         Element::line(where_id, "Pick where", wanted)
            .with_hint("(any member)")
            .when(is_table),
         Element::line(order_id, "Pick order", order)
            .with_hint(format!("(the {ORDER_INDEX} order)"))
            .when(is_table),
         choice_of(&choose_id, "Pick", &choose, pick_choices).when(is_table),
         choice_of(&else_id, "Else", &fallback, PICK_ELSE).when(is_table),
      ]
   }

   /// Takes a change of the rules. Tells whether it was one.
   pub(super) fn rules_input(&mut self, id: &str, input: &Input) -> bool {
      let text = input.text().unwrap_or_default().trim().to_string();
      let rule = self.rule as i64;

      match id {
         RULES => self.rule = text.parse().unwrap_or(self.rule),
         WHEN => {
            self.change(RULE_LABEL, |project, name| {
               project.set_combine_rule(name, rule, "when", given(&text))
            });
         }
         CHANCE | OUT_OF => self.set_chance(id, &text),
         WEIGHT => {
            self.change(RULE_LABEL, |project, name| {
               project.set_combine_weight(name, rule, &text)
            });
         }
         "rule.remove" => {
            self.change("Remove combination rule", |project, name| {
               project.remove_combine_rule(name, rule)
            });
         }
         "rule.up" => self.move_rule(-1),
         "rule.down" => self.move_rule(1),
         _ => match id.strip_prefix(PICK_PREFIX) {
            Some(part) => self.set_pick(part, text),
            None => return self.ask_for_rule(id),
         },
      }

      true
   }

   fn move_rule(&mut self, distance: isize) {
      let count = self.method.as_ref().map_or(0, |(_, shown)| shown.rules);
      let rule = self.rule;
      let to = rule.checked_add_signed(distance).filter(|to| *to < count);
      let is_moved = self.change("Move combination rule", |project, name| {
         project.move_combine_rule(name, rule as i64, distance)
      });

      if let (true, Some(to)) = (is_moved, to) {
         self.rule = to;
      }
   }

   /// Writes the chosen rule's chance from the page: without a value it always counts.
   fn set_chance(&mut self, id: &str, text: &str) {
      let form = self.form_of_rule();
      let shown = |own: &str| {
         form
            .iter()
            .find(|element| element.id == own)
            .map(|own| own.value.clone())
      };
      let now = |own: &str| {
         if own == id {
            text.to_string()
         } else {
            shown(own).unwrap_or_default()
         }
      };
      let (value, out_of) = (now(CHANCE), now(OUT_OF).parse().ok());
      let rule = self.rule as i64;
      self.change(RULE_LABEL, |project, name| {
         project.set_combine_chance(name, rule, value.trim(), out_of)
      });
   }

   fn form_of_rule(&self) -> Vec<Element> {
      let Some((method, _)) = &self.method else {
         return Vec::new();
      };
      self.rule_form(rules_of(method).get(self.rule).copied(), offers_results(method))
   }

   /// Writes the chosen table rule's pick from the page; what is as usual is left out.
   fn set_pick(&mut self, part: &str, text: String) {
      let rules = self.method.as_ref().map(|(method, _)| rules_of(method));
      let mut parts = pick_of(rules.and_then(|rules| rules.get(self.rule).copied()));

      if let Some(at) = PICK_PARTS.iter().position(|own| *own == part) {
         parts[at] = text;
      }

      let usual = pick_of(None);
      let mut pick = Json::object([]);

      for ((key, value), usual) in PICK_PARTS.iter().zip(&parts).zip(&usual) {
         if !value.trim().is_empty() && value != usual {
            pick.set(key, value.trim());
         }
      }

      let rule = self.rule as i64;
      self.change(RULE_LABEL, |project, name| {
         project.set_combine_rule(name, rule, "pick", Some(pick).filter(Json::is_true))
      });
   }

   /// Asks what a new rule holds. Tells whether that was wanted.
   fn ask_for_rule(&mut self, id: &str) -> bool {
      let [recipe, table, expression] = ADD_RULES;

      if id == recipe {
         let species = self.desk.project.names(Kind::Species);
         let first = species.first().cloned().unwrap_or_default();
         self.desk.ask(Ask::form(
            recipe,
            "Add recipe",
            "OK",
            vec![
               Element::line(
                  "name",
                  "Inputs (comma separated: species, any, FIELD=VALUE, type=TYPE, item=ITEM or when=CONDITION):",
                  "",
               ),
               choice_of(GIVES, "Gives:", &first, species),
            ],
         ));
      } else if id == table {
         let tables = self.method.as_ref().map(|(_, shown)| shown.tables.clone());
         self.desk.ask_choice(
            table,
            "Add table rule",
            "Table:",
            &tables.unwrap_or_default(),
            false,
         );
      } else if id == expression {
         self.desk.ask_name(
            expression,
            "Add expression rule",
            "Species (e.g. first.species):",
            "",
         );
      } else {
         return false;
      }

      true
   }

   /// Takes what a new rule holds. Tells whether it was that.
   pub(super) fn rules_answer(&mut self, id: &str, answer: &Answer) -> bool {
      let Some(kind) = ADD_RULES.iter().position(|own| *own == id) else {
         return false;
      };
      let text = answer.value("name").unwrap_or_default();
      let rule = if kind == 0 {
         let matchers = Json::Array(parse_matchers(text));
         let result = answer.value(GIVES).unwrap_or_default();
         Json::object([(RULE_KINDS[0], matchers), ("result", result.into())])
      } else {
         Json::object([(RULE_KINDS[kind], text.into())])
      };
      let count = self.method.as_ref().map_or(0, |(_, shown)| shown.rules);
      let place = (count > 0).then_some(self.rule as i64 + 1);
      self.change("Add combination rule", |project, name| {
         project.add_combine_rule(name, rule, place)
      });
      true
   }
}
