//! What an item is in the bag and what using it does.

use crate::battle::item_effects::{MAX_BONUS, NEW_FIELD_AMOUNT};
use crate::battle::items::{
   FLAG_FIELDS, POCKET_KEY, PRICE_KEY, TARGET_KEY, USE_HOOKS, USE_KEY, hooks_needed,
};
use crate::compilers::battle::field::MAX_AMOUNT;
use crate::compilers::battle::inventory::{ITEM_TARGETS, ITEM_USES, MAX_PRICE};
use crate::error::Outcome;
use crate::json::Json;
use crate::studio::battle::{Desk, NONE_TEXT, choice_of, chosen, row};
use crate::studio::form::{Element, Input};

/// The titles and tips of [`FLAG_FIELDS`].
const FLAG_TEXTS: [(&str, &str); FLAG_FIELDS.len()] = [
   ("Key item", "Never consumed or sold"),
   ("Consumed", "A use with an effect takes one from the bag"),
   ("Holdable", "A party member may hold it"),
   ("Usable on eggs", "it may be used on an egg (refused by default)"),
];

/// The bonus proposed for an item that does not recruit yet.
const NEW_BONUS: i64 = 10;

/// What the ids of the buttons that add a use hook start with.
const ADD_HOOK: &str = "add:";

const NO_RULES: &str = " (no recruit rules: Structure > Recruit)";
const NO_RULES_YET: &str = " (no recruit rules yet: Structure > Recruit)";

/// The fields of an item, and what the user wants its use to do before a button writes it.
#[derive(Default)]
pub struct ItemFields {
   /// The item and the state of the documents the values below are of.
   shown: Option<(String, Vec<u64>)>,
   bonus: i64,
   effect: String,
   amount: i64,
}

impl ItemFields {
   /// Follows the item shown and what its logic says.
   pub fn refresh(&mut self, desk: &Desk, item: Option<&str>) {
      let project = &desk.project;
      let now = item.map(|item| (item.to_string(), project.revisions()));

      if now == self.shown {
         return;
      }

      self.shown = now;
      let Some(item) = item else {
         return;
      };
      let recruit = project.recruit_call(item).ok().flatten();
      let bonus = recruit.map_or(Some(NEW_BONUS), |(bonus, _)| bonus.parse().ok());
      self.bonus = bonus.unwrap_or(self.bonus);
      let started = project.item_field_effect(item).ok().flatten();
      let amount = started.as_ref().and_then(|(_, amount)| amount.parse().ok());
      self.amount = amount.unwrap_or(NEW_FIELD_AMOUNT);
      let first = || project.field_effect_units().into_iter().next();
      let effect = started.or_else(first).map(|(effect, _)| effect);
      self.effect = effect.unwrap_or_default();
   }

   fn bag(&self, desk: &Desk, item: &str) -> Outcome<Element> {
      let project = &desk.project;
      let fields = project.item_fields(item)?;
      let value = |field: &str| fields.iter().find(|(own, _)| *own == field).map(|(_, own)| own);
      let word = |field: &str| value(field).and_then(Json::as_text);
      let pockets = std::iter::once(NONE_TEXT.to_string()).chain(project.pocket_names());
      let price = value(PRICE_KEY).and_then(Json::as_integer).unwrap_or_default();
      let flags = FLAG_FIELDS
         .into_iter()
         .zip(FLAG_TEXTS)
         .map(|(field, (title, tip))| {
            let is_on = value(field).and_then(Json::as_bool).unwrap_or_default();
            Element::check(field, title, is_on).with_tip(tip)
         });
      let elements = vec![
         choice_of(
            POCKET_KEY,
            "Pocket",
            word(POCKET_KEY).unwrap_or(NONE_TEXT),
            pockets,
         ),
         Element::number(PRICE_KEY, "Price", price, 0, MAX_PRICE),
         choice_of(USE_KEY, "Use", word(USE_KEY).unwrap_or_default(), ITEM_USES),
         choice_of(
            TARGET_KEY,
            "Target",
            word(TARGET_KEY).unwrap_or_default(),
            ITEM_TARGETS,
         ),
         row("flags", flags.collect()),
      ];
      Ok(Element::section("bag", "Bag and use", true, elements))
   }

   fn use_text(&self, desk: &Desk, item: &str) -> Outcome<(String, Vec<Element>)> {
      let project = &desk.project;
      let usage = project.item_field(item, USE_KEY)?;
      let usage = usage.as_text().unwrap_or_default();
      let needed: Vec<String> = hooks_needed(usage)
         .iter()
         .map(|hook| format!("on {hook}"))
         .collect();
      let needed = if needed.is_empty() {
         "no use logic".to_string()
      } else {
         needed.join(", ")
      };
      let mut texts = vec![format!("# use {usage}: {needed}")];
      let mut buttons = Vec::new();

      for (hook, text) in project.use_logic(item)? {
         let tip = format!("Write `on {hook} {{ fail; }}` into the item's logic (its use grows to cover it)");
         let button = Element::button(format!("{ADD_HOOK}{hook}"), format!("Add {hook}"), tip);
         buttons.push(button.when(text.is_none()));
         texts.push(text.unwrap_or_else(|| format!("# no `on {hook}` handler")));
      }

      Ok((texts.join("\n\n"), buttons))
   }

   fn recruiting(&self, desk: &Desk, item: &str) -> Outcome<Element> {
      let project = &desk.project;
      let has_rules = project.has_recruit_rules();
      let more = |text| if has_rules { "" } else { text };
      let info = match project.recruit_call(item)? {
         None => format!("does not recruit{}", more(NO_RULES)),
         Some((bonus, _)) => format!("recruits with bonus {bonus}{}", more(NO_RULES_YET)),
      };
      let bonus = Element::number("recruit.bonus", "Recruit bonus", self.bonus, 0, MAX_BONUS)
         .with_tip("The bonus the item passes the ruleset's recruit_odds pipeline");
      let button = Element::button(
         "recruit.set",
         "Recruit",
         "The item recruits the battler it is used on (use_battle; battle use, target battler)",
      );
      Ok(row(
         "recruit",
         vec![bonus, button, Element::text("recruit.info", info)],
      ))
   }

   fn field_effect(&self, desk: &Desk, item: &str) -> Outcome<Element> {
      let effects = desk.project.field_effect_units();
      let has_effects = !effects.is_empty();
      let info = match desk.project.item_field_effect(item)? {
         Some((effect, amount)) => {
            let unit = effects.iter().find(|(name, _)| *name == effect);
            let unit = unit.map_or("", |(_, unit)| unit);
            format!("starts {effect} for {amount} {unit}")
               .trim_end()
               .to_string()
         }
         None if has_effects => "starts none".to_string(),
         None => "no field effects (Structure > Field effects)".to_string(),
      };
      let names = effects.into_iter().map(|(name, _)| name);
      let button = Element::button(
         "field.set",
         "Start",
         "The item's use_field logic starts the field effect (field use)",
      );
      Ok(row(
         "field",
         vec![
            choice_of("field.effect", "Field effect", &self.effect, names).when(has_effects),
            Element::number("field.amount", "", self.amount, 1, MAX_AMOUNT).when(has_effects),
            button.when(has_effects),
            Element::text("field.info", info),
         ],
      ))
   }

   /// The fields and the use logic.
   pub fn form(&self, desk: &Desk, item: &str) -> Vec<Element> {
      let logic = || {
         let (text, buttons) = self.use_text(desk, item)?;
         let elements = vec![
            Element::text("use_text", text),
            row("hooks", buttons),
            self.recruiting(desk, item)?,
            self.field_effect(desk, item)?,
         ];
         Ok(Element::section("use_logic", "Use logic", true, elements))
      };
      [("bag", self.bag(desk, item)), ("use_logic", logic())]
         .into_iter()
         .map(|(id, part): (&str, Outcome<Element>)| {
            part.unwrap_or_else(|problem| Element::problem(id, problem.message()))
         })
         .collect()
   }

   /// Takes what the user did with an element.
   pub fn input(&mut self, desk: &mut Desk, item: &str, id: &str, input: &Input) {
      let text = input.text().unwrap_or_default();
      let mut set = |value: Json| {
         let is_same = desk.project.item_field(item, id).is_ok_and(|own| own == value);

         if !is_same {
            desk.edit(&format!("Item {id}"), |project| {
               project.set_item_field(item, id, value)
            });
         }
      };

      match id {
         POCKET_KEY => set(chosen(text).map_or(Json::Null, Json::from)),
         PRICE_KEY => {
            if let Some(price) = input.number() {
               set(price.into());
            }
         }
         USE_KEY | TARGET_KEY => set(text.into()),
         flag if FLAG_FIELDS.contains(&flag) => set(input.flag().into()),
         "recruit.bonus" => self.bonus = input.number().unwrap_or(self.bonus),
         "field.effect" => self.effect = text.to_string(),
         "field.amount" => self.amount = input.number().unwrap_or(self.amount),
         "recruit.set" => {
            let (label, bonus) = ("Recruit logic", self.bonus);
            desk.edit(label, |project| {
               project.set_recruit_logic(item, bonus, None, label)
            });
         }
         "field.set" if !self.effect.is_empty() => {
            let (label, effect, amount) = ("Item field effect", &self.effect, self.amount);
            desk.edit(label, |project| {
               project.set_item_field_effect(item, effect, amount, label)
            });
         }
         _ => {
            let hook = id.strip_prefix(ADD_HOOK);

            if let Some(hook) = hook.filter(|hook| USE_HOOKS.contains(hook)) {
               let label = "Add use logic";
               desk.edit(label, |project| project.add_use_handler(item, hook, label));
            }
         }
      }
   }
}
