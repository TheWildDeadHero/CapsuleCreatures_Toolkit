//! The panel of recruiting: the rules of an attempt, its messages, and a preview of its odds.

use std::rc::Rc;

use crate::battle::Kind as ListKind;
use crate::battle::structure::recruiting::{
   CHECKS_KEY, ITEM_ROLE_KEY, NEW_CHECKS, OWNED_KEY, RATE_INPUT, RATE_KEY, RecruitRules, STATUS_INPUT,
};
use crate::compilers::battle::common::U8_MAX;
use crate::compilers::battle::recruit::{
   KEEPS, MAX_CHECKS, NO_STATUS, OWNED, RECRUIT_KEY, RECRUIT_PIPELINE, REFUSALS,
};
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::studio::battle::{
   BattleSession, Desk, Manifest, NONE_TEXT, Panel, choice_of, chosen, column, row,
};
use crate::studio::form::{CellForm, Element, Input, Kind, Row, Tone};

const NOTE: &str = "An item recruits with `recruit holder BONUS;` in its use_battle logic (Content > Items: Recruit). \
                    The engine then makes the checks, each a draw against the ruleset's recruit_odds; every check \
                    passed and the creature joins the party, else the storage boxes (Structure > Storage), and the \
                    battle ends.";

/// The table of the status bonuses.
const BONUSES: &str = "bonuses";
const BONUS_COLUMN: usize = 1;

const BREAK_FREE: &str = "break_free";
const EGGS: &str = "allow_eggs";

/// What the check boxes and choices that stand for one of several things begin with.
const KEEP: &str = "keep";
const CONSUMES: &str = "consumes";
const MESSAGE: &str = "message";
const PREVIEW: &str = "preview";

/// The top of the preview's numbers, and the hit points a target has in it.
const PERCENT: i64 = 100;

/// What the preview starts with.
const PREVIEW_HP: i64 = 50;
const PREVIEW_LEVEL: i64 = 10;

/// What the odds are shown for.
#[derive(Clone, Debug, Default, PartialEq)]
struct Attempt {
   species: String,
   hp: i64,
   item: String,
   rate_bonus: i64,
   status: String,
   level: i64,
}

/// The panel.
pub struct RecruitPanel {
   desk: Desk,
   attempt: Attempt,
   /// The items that recruit, with their bonus and what they add to the rate.
   items: Vec<(String, String, Option<String>)>,
   odds: String,
   /// The edits the items were read after.
   read: Option<Vec<u64>>,
   /// What the odds were worked out for.
   worked_out: Option<(Vec<u64>, Attempt)>,
}

/// Boxes beside each other, one for each name.
fn boxes(part: &str, label: &str, names: &[&str], ticked: &[String], enabled: bool) -> Element {
   let mut elements = vec![Element::text(format!("{part}.title"), label)];
   elements.extend(names.iter().map(|name| {
      let is_ticked = ticked.iter().any(|own| own == name);
      Element::check(format!("{part}.{name}"), *name, is_ticked).when(enabled)
   }));
   row(part, elements)
}

/// The names with one of them ticked or not.
fn ticked_after(names: &[&str], ticked: &[String], changed: &str, is_ticked: bool) -> Vec<String> {
   let is_kept = |name: &&&str| {
      if **name == changed {
         is_ticked
      } else {
         ticked.iter().any(|own| own == *name)
      }
   };
   let kept = names.iter().filter(is_kept);
   kept.map(|name| name.to_string()).collect()
}

fn with_none(names: Vec<String>) -> Vec<String> {
   std::iter::once(NONE_TEXT.to_string()).chain(names).collect()
}

fn first_unless_there(now: &mut String, names: &[String]) {
   if !names.contains(now) {
      *now = names.first().cloned().unwrap_or_default();
   }
}

impl RecruitPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
         attempt: Attempt {
            hp: PREVIEW_HP,
            level: PREVIEW_LEVEL,
            status: NO_STATUS.to_string(),
            ..Attempt::default()
         },
         items: Vec::new(),
         odds: String::new(),
         read: None,
         worked_out: None,
      }
   }

   // -- the preview --------------------------------------------------------------------------------------------------

   /// Takes over what the chosen item adds to the rate.
   fn take_item_rate(&mut self) {
      let item = self.items.iter().find(|(name, ..)| *name == self.attempt.item);
      let rate = item.and_then(|(_, _, rate)| rate.as_ref()?.parse().ok());
      self.attempt.rate_bonus = rate.unwrap_or_default();
   }

   fn work_out(&self, rules: &RecruitRules) -> Outcome<String> {
      let attempt = &self.attempt;
      let project = &self.desk.project;
      let item = self.items.iter().find(|(name, ..)| *name == attempt.item);
      let bonus = item.and_then(|(_, bonus, _)| bonus.parse::<u32>().ok());
      let status = rules
         .status_bonus
         .iter()
         .find(|(name, _)| *name == attempt.status);
      let status = status.and_then(|(_, bonus)| bonus.as_integer());
      let inputs = [
         ("target_hp", attempt.hp.max(1)),
         ("target_max_hp", PERCENT),
         (RATE_INPUT, project.recruit_rate_of(&attempt.species)?),
         ("bonus", bonus.unwrap_or_default().into()),
         (STATUS_INPUT, status.unwrap_or_default()),
         ("target_level", attempt.level),
         ("user_level", attempt.level),
         ("rate_bonus", attempt.rate_bonus),
      ];
      let odds = project.recruit_odds(&inputs.map(|(name, value)| (name.to_string(), value)))?;
      Ok(odds.text())
   }

   fn follow_preview(&mut self) {
      let state = (self.desk.revisions(), self.attempt.clone());

      if self.worked_out.as_ref() == Some(&state) {
         return;
      }

      self.worked_out = Some(state);
      let project = &self.desk.project;
      let is_shown = project.has_recruit_rules() && !self.attempt.species.is_empty();
      self.odds = if is_shown {
         let rules = project.recruit_rules();
         self
            .work_out(&rules)
            .unwrap_or_else(|problem| problem.to_string())
      } else {
         String::new()
      };
   }

   fn preview(&self, rules: &RecruitRules) -> Element {
      let attempt = &self.attempt;
      let species = self.desk.project.names(ListKind::Species);
      let items = self.items.iter().map(|(name, ..)| name.clone());
      let statuses = rules.status_bonus.iter().map(|(name, _)| name.clone());
      Element::section(
         PREVIEW,
         "Odds preview (recruit_odds)",
         true,
         vec![
            choice_of("preview.species", "Species", &attempt.species, species),
            Element::number("preview.hp", "HP", attempt.hp, 1, PERCENT).in_unit(" % HP"),
            choice_of("preview.item", "Item", &attempt.item, items),
            Element::number(
               "preview.rate_bonus",
               "Rate bonus",
               attempt.rate_bonus,
               -U8_MAX,
               U8_MAX,
            )
            .with_tip("recruit_odds' rate_bonus: what `recruit holder BONUS rate N` adds to the rate"),
            choice_of("preview.status", "Status", &attempt.status, statuses),
            Element::number("preview.level", "Levels", attempt.level, 1, PERCENT),
            Element::text("odds", &self.odds),
         ],
      )
   }

   fn preview_input(&mut self, part: &str, input: &Input) {
      let text = input.text().unwrap_or_default().to_string();
      let attempt = &mut self.attempt;
      let number = |now: i64| input.number().unwrap_or(now);

      match part {
         "species" => attempt.species = text,
         "hp" => attempt.hp = number(attempt.hp),
         "item" => {
            attempt.item = text;
            self.take_item_rate();
         }
         "rate_bonus" => attempt.rate_bonus = number(attempt.rate_bonus),
         "status" => attempt.status = text,
         "level" => attempt.level = number(attempt.level),
         _ => {}
      }
   }

   // -- the rules ----------------------------------------------------------------------------------------------------

   fn switches(&self, is_stated: bool) -> Element {
      let is_piped = self.desk.project.has_recruit_pipeline();
      let state = if is_stated {
         "Recruitment is on."
      } else {
         "No recruitment: no item can recruit."
      };
      let pipeline = if is_piped {
         format!("The ruleset lists {RECRUIT_PIPELINE}.")
      } else {
         format!("The ruleset lists no {RECRUIT_PIPELINE} (Add pipeline).")
      };
      row(
         "switches",
         vec![
            Element::text("state", format!("{state} {pipeline}")),
            Element::button(
               "add_pipeline",
               "Add pipeline",
               "Write a neutral recruit_odds into the ruleset (rate + bonus + status, percent)",
            )
            .when(!is_piped),
            Element::button("enable", "Enable", "Give the structure a recruit section")
               .when(!is_stated && is_piped),
            Element::button("disable", "Disable", "Take the recruit section out").when(is_stated),
         ],
      )
   }

   fn rules(&self, rules: &RecruitRules, is_stated: bool) -> Element {
      let project = &self.desk.project;
      let none = |name: &Option<String>| name.clone().unwrap_or(NONE_TEXT.to_string());
      let checks = rules.checks.as_integer().filter(|checks| *checks != 0);
      let refusals = REFUSALS.map(|(name, _)| name);
      let (roles, fields) = (project.role_names(), project.species_field_names());
      let takes_eggs = project.section_takes_eggs(RECRUIT_KEY);
      Element::section(
         "rules",
         "Rules",
         true,
         vec![
            Element::number(CHECKS_KEY, "Checks", checks.unwrap_or(NEW_CHECKS), 1, MAX_CHECKS)
               .when(is_stated),
            choice_of(RATE_KEY, "Recruit rate", &none(&rules.rate), with_none(fields)).when(is_stated),
            choice_of(OWNED_KEY, "Owned battlers", &rules.owned, OWNED).when(is_stated),
            choice_of(
               ITEM_ROLE_KEY,
               "Item role",
               &none(&rules.item_role),
               with_none(roles),
            )
            .when(is_stated),
            boxes(KEEP, "Keeps", &KEEPS, &rules.keep, is_stated),
            boxes(
               CONSUMES,
               "Refusals use the item up",
               &refusals,
               &rules.refusal_consumes,
               is_stated,
            ),
            Element::check(EGGS, "Eggs may be recruited", takes_eggs).when(is_stated),
         ],
      )
   }

   fn bonuses(&self, rules: &RecruitRules, is_stated: bool) -> Element {
      let given = self.desk.project.value(RECRUIT_KEY);
      let given = given.as_ref().and_then(|own| own.get("status_bonus"));
      let shown = |(status, bonus): &(String, Json)| {
         let line = Row::new(status, [status.clone(), plain(bonus)]);

         if given.is_some_and(|given| given.has(status)) {
            line.with_cell_tip(BONUS_COLUMN, "stated")
         } else {
            line
               .with_cell_tip(BONUS_COLUMN, "default (the none row's value)")
               .with_cell_tone(BONUS_COLUMN, Tone::Faint)
         }
      };
      let rows = rules.status_bonus.iter().map(shown).collect();
      let columns = [("Status", CellForm::Text), ("Bonus", CellForm::Edit)];
      let table = Element::table(BONUSES, "", columns, rows);
      Element::section(
         "status_bonuses",
         "Status bonuses",
         true,
         vec![table.growing().when(is_stated)],
      )
      .growing()
   }

   fn messages(&self, rules: &RecruitRules, is_stated: bool) -> Element {
      let keys = with_none(self.desk.project.message_keys());
      let mut elements: Vec<Element> = rules
         .messages
         .iter()
         .map(|(moment, key)| {
            let id = format!("{MESSAGE}.{moment}");
            choice_of(&id, moment, key.as_deref().unwrap_or(NONE_TEXT), keys.clone()).when(is_stated)
         })
         .collect();
      let line = Element::line(BREAK_FREE, "broke free", rules.break_free.join(", "));
      elements.push(
         line
            .with_tip("Message keys by the checks passed (the last one for more), comma separated")
            .when(is_stated),
      );
      Element::section("messages", "Messages", true, elements)
   }

   fn items_text(&self) -> String {
      let shown = |(name, bonus, rate): &(String, String, Option<String>)| {
         let rate = rate.as_ref().map(|rate| format!(", rate {rate}"));
         format!("{name} (bonus {bonus}{})", rate.unwrap_or_default())
      };
      let items: Vec<String> = self.items.iter().map(shown).collect();
      let items = if items.is_empty() {
         "none (Content > Items: Recruit)".to_string()
      } else {
         items.join(", ")
      };
      format!("Items that recruit: {items}")
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn set_bonus(&mut self, status: &str, text: &str) {
      let text = text.trim();
      let value = match text.parse::<i64>() {
         Ok(value) if value >= 0 => Some(value),
         _ if text.is_empty() => None,
         _ => return self.desk.touch(),
      };
      self.desk.edit("Recruit status bonus", |project| {
         project.set_recruit_status_bonus(status, value)
      });
   }

   fn box_input(&mut self, part: &str, name: &str, is_ticked: bool) {
      let rules = self.desk.project.recruit_rules();

      if part == KEEP {
         let kept = ticked_after(&KEEPS, &rules.keep, name, is_ticked);
         self
            .desk
            .edit("Recruit keep", |project| project.set_recruit_keep(&kept));
      } else {
         let names = REFUSALS.map(|(name, _)| name);
         let refused = ticked_after(&names, &rules.refusal_consumes, name, is_ticked);
         self.desk.edit("Recruit refusal consumes", |project| {
            project.set_recruit_refusal_consumes(&refused)
         });
      }
   }

   fn field_input(&mut self, id: &str, input: &Input) {
      let text = input.text().unwrap_or_default();

      match id {
         "enable" => {
            self.desk.edit("Enable recruitment", |project| {
               project.enable_recruiting(NEW_CHECKS)
            });
         }
         "disable" => {
            self
               .desk
               .edit("Disable recruitment", |project| project.disable_recruiting());
         }
         "add_pipeline" => {
            self
               .desk
               .edit("Add recruit_odds", |project| project.add_recruit_pipeline());
         }
         CHECKS_KEY | RATE_KEY | OWNED_KEY | ITEM_ROLE_KEY => {
            self.desk.edit(&format!("Recruit {id}"), |project| {
               project.set_recruit_field(id, chosen(text))
            });
         }
         EGGS => {
            let takes_eggs = input.flag();
            self.desk.edit("Recruit eggs", |project| {
               project.set_egg_refusal(RECRUIT_KEY, "", takes_eggs)
            });
         }
         BREAK_FREE => {
            let keys = text.split(',').map(str::trim).filter(|key| !key.is_empty());
            let keys: Vec<String> = keys.map(str::to_string).collect();

            if keys != self.desk.project.recruit_rules().break_free {
               self.desk.edit("Recruit break free", |project| {
                  project.set_recruit_break_free(&keys)
               });
            }
         }
         _ => {}
      }
   }
}

impl Panel for RecruitPanel {
   fn id(&self) -> &'static str {
      "recruit"
   }

   fn title(&self) -> String {
      "Recruit".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let revisions = self.desk.revisions();

      if self.read.as_ref() != Some(&revisions) {
         self.read = Some(revisions);
         let project = &self.desk.project;
         self.items = project.recruit_items().unwrap_or_default();
         let items: Vec<String> = self.items.iter().map(|(name, ..)| name.clone()).collect();
         let statuses = with_none(project.status_names()).split_off(1);
         first_unless_there(&mut self.attempt.species, &project.names(ListKind::Species));
         first_unless_there(&mut self.attempt.item, &items);

         if !statuses.contains(&self.attempt.status) {
            self.attempt.status = NO_STATUS.to_string();
         }

         self.take_item_rate();
      }

      self.follow_preview();
   }

   fn form(&self) -> Element {
      let project = &self.desk.project;
      let is_stated = project.has_recruit_rules();
      let rules = project.recruit_rules();
      let left = vec![self.rules(&rules, is_stated), self.bonuses(&rules, is_stated)];
      let right = vec![self.messages(&rules, is_stated), self.preview(&rules)];
      let body = Element::group(
         Kind::Split,
         "body",
         vec![column("left", left).growing(), column("right", right).growing()],
      );
      column(
         "recruit",
         vec![
            Element::note("note", NOTE),
            self.switches(is_stated),
            body.growing(),
            Element::text("items", self.items_text()),
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id.split_once('.'), &input) {
         (_, Input::EditCell(status, BONUS_COLUMN, text)) if id == BONUSES => self.set_bonus(status, text),
         (Some((PREVIEW, part)), _) => self.preview_input(part, &input),
         (Some((part @ (KEEP | CONSUMES), name)), _) => self.box_input(part, name, input.flag()),
         (Some((MESSAGE, moment)), Input::Value(key)) => {
            self.desk.edit("Recruit message", |project| {
               project.set_recruit_message(moment, chosen(key))
            });
         }
         _ => self.field_input(id, &input),
      }
   }
}
