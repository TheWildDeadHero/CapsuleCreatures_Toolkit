//! The panel of growth and training: what stops a transformation, the values rules read, what a defeated foe trains,
//! and every rule of the data.

use std::rc::Rc;

use crate::battle::structure::transformation::{
   BLOCKED_KEY, CANCEL_KEY, CONTEXT_VALUES_KEY, ContextRow, DEFAULT_KEY, FORM_ROLE_KEY, GAIN_KEY,
   GrowthRuleRow, LEARN_KEY, POINT_KEY, RANGE_KEY, STAT_CAP_KEY, TOTAL_CAP_KEY, YIELDS_KEY, cancellable,
};
use crate::compilers::battle::growth::GAIN_ARGUMENTS;
use crate::json::{Json, plain};
use crate::studio::battle::{
   BattleSession, Desk, Manifest, NONE_TEXT, Panel, choice_of, choices, chosen, column, row,
};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask};

const NOTE: &str = "A species' rules (Content > Species: Transformations, Forms) are expressions over the record, its \
                    stats (stat.NAME), its species' fields (species.NAME), the trigger, the item and the context values \
                    below. Training values are gained for each defeated foe by everyone sharing its experience.";

const CONTEXTS: &str = "contexts";
const VALUES_COLUMN: usize = 2;
const DEFAULT_COLUMN: usize = 3;

const YIELDS: &str = "yields";
const YIELD_COLUMN: usize = 1;

/// What the boxes of the triggers begin with.
const CANCEL: &str = "cancel";

/// The questions: a new context value, and other names for one.
const ASK_CONTEXT: &str = "add.context";
const ASK_ANYWAY: &str = "anyway";

/// The panel.
pub struct TrainingPanel {
   desk: Desk,
   contexts: Vec<ContextRow>,
   /// The chosen context value.
   context: String,
   training: Option<Json>,
   gains: Vec<String>,
   points: Vec<String>,
   most_of_stat: i64,
   rules: Vec<GrowthRuleRow>,
   /// The edits all this was read after.
   read: Option<Vec<u64>>,
   /// A context value and the names it waits to get.
   waiting: Option<(String, Json)>,
}

fn with_none(names: impl IntoIterator<Item = String>) -> Vec<String> {
   std::iter::once(NONE_TEXT.to_string()).chain(names).collect()
}

/// The parts of a text between commas, without the empty ones.
fn parts_of(text: &str) -> Vec<String> {
   let parts = text.split(',').map(str::trim).filter(|part| !part.is_empty());
   parts.map(str::to_string).collect()
}

/// The values of a context value as the table shows them, and its default.
fn shown_values(context: &ContextRow) -> (String, String) {
   let place = usize::try_from(context.default).ok();
   let default = place.and_then(|place| context.values.get(place));
   let default = default.cloned().unwrap_or(context.default.to_string());

   if context.values.is_empty() {
      let (low, high) = context.range;
      (format!("{low},{high}"), default)
   } else {
      (context.values.join(", "), default)
   }
}

impl TrainingPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
         contexts: Vec::new(),
         context: String::new(),
         training: None,
         gains: Vec::new(),
         points: Vec::new(),
         most_of_stat: 0,
         rules: Vec::new(),
         read: None,
         waiting: None,
      }
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn transformation(&self) -> Element {
      let project = &self.desk.project;
      let own = project.transformation();
      let stops = own.entries(CANCEL_KEY);
      let mut boxes = vec![Element::text("cancel.title", "Player may stop")];
      boxes.extend(cancellable().into_iter().map(|trigger| {
         let is_ticked = stops.iter().any(|own| own.as_text() == Some(trigger));
         Element::check(format!("{CANCEL}.{trigger}"), trigger, is_ticked)
      }));
      let role = own.text(FORM_ROLE_KEY).unwrap_or(NONE_TEXT);
      Element::section(
         "transformation",
         "Transformation",
         true,
         vec![
            row(CANCEL, boxes),
            Element::line(
               BLOCKED_KEY,
               "Blocked while",
               own.text(BLOCKED_KEY).unwrap_or_default(),
            )
            .with_hint("none (e.g. held_item == still_stone && trigger != item_use)"),
            Element::check(
               LEARN_KEY,
               "A transformed creature learns its new species' moves of its level",
               learns(&own),
            ),
            choice_of(
               FORM_ROLE_KEY,
               "Form role",
               role,
               with_none(project.form_role_choices()),
            ),
         ],
      )
   }

   fn context_table(&self) -> Element {
      let columns = [
         ("#", CellForm::Text),
         ("Name", CellForm::Text),
         ("Values (or range lo,hi)", CellForm::Edit),
         ("Default", CellForm::Edit),
         ("From", CellForm::Text),
         ("Read by", CellForm::Text),
      ];
      let shown = |context: &ContextRow| {
         let (values, default) = shown_values(context);
         let readers = if context.readers.is_empty() {
            "-".to_string()
         } else {
            context.readers.join(", ")
         };
         let cells = [
            context.index.to_string(),
            context.name.clone(),
            values,
            default,
            context.source.to_string(),
            readers,
         ];
         Row::new(&context.name, cells)
      };
      let rows = self.contexts.iter().map(shown).collect();
      Element::section(
         "contexts.part",
         "Context values",
         true,
         vec![
            Element::table(CONTEXTS, &self.context, columns, rows).growing(),
            row(
               "contexts.buttons",
               vec![
                  Element::button("context.add", "Add...", "Add a context value"),
                  Element::button(
                     "context.remove",
                     "Remove",
                     "Remove the selected value (no rule reads it)",
                  )
                  .when(!self.context.is_empty()),
               ],
            ),
         ],
      )
      .growing()
   }

   fn training_form(&self) -> Element {
      let project = &self.desk.project;
      let is_on = self.training.is_some();
      let none = Json::Null;
      let own = self.training.as_ref().unwrap_or(&none);
      let stats = project.stat_keys();
      let fields = with_none(project.species_field_names());
      let given = own.get(YIELDS_KEY);
      let yields = stats.iter().map(|stat| {
         let field = given.and_then(|given| given.text(stat)).unwrap_or(NONE_TEXT);
         Row::new(stat, [stat.as_str(), field])
      });
      let yields = yields.collect();
      let fields = CellForm::Choice(choices(fields));
      let columns = [
         ("Stat", CellForm::Text),
         ("Yield field", if is_on { fields } else { CellForm::Text }),
      ];
      let cap = |key: &str| own.integer(key).unwrap_or_default();
      let most = self.most_of_stat;
      let most_in_all = most * stats.len() as i64;
      let point = own.text(POINT_KEY).filter(|point| !point.is_empty());
      let gain = own.get(GAIN_KEY).map(plain).unwrap_or_default();
      Element::section(
         "training.part",
         "Training",
         true,
         vec![
            Element::check("training", "Training values", is_on),
            row(
               "gain.row",
               vec![
                  choice_of(GAIN_KEY, "Gain per foe", &gain, self.gains.clone()).when(is_on),
                  Element::text("gain.arguments", format!("({})", GAIN_ARGUMENTS.join(", "))),
                  Element::button("open_formula", "Formula...", "Show the formula on Logic > Rules")
                     .when(!gain.is_empty()),
               ],
            ),
            Element::number(STAT_CAP_KEY, "Most of one stat", cap(STAT_CAP_KEY), 0, most).when(is_on),
            Element::number(TOTAL_CAP_KEY, "Most in all", cap(TOTAL_CAP_KEY), 0, most_in_all).when(is_on),
            choice_of(
               POINT_KEY,
               "Gain point",
               point.unwrap_or(NONE_TEXT),
               with_none(self.points.clone()),
            )
            .when(is_on),
            Element::table(YIELDS, "", columns, yields).growing(),
         ],
      )
      .growing()
   }

   fn rule_table(&self) -> Element {
      let columns = ["#", "Rule", "When", "Looked at on", "Reads"];
      let columns = columns.map(|title| (title, CellForm::Text));
      let shown = |(index, rule): (usize, &GrowthRuleRow)| {
         let cells = [
            index.to_string(),
            rule.owner.clone(),
            rule.when.clone(),
            rule.on.join(", "),
            rule.reads.join(", "),
         ];
         Row::new(index.to_string(), cells)
      };
      let rows = self.rules.iter().enumerate().map(shown).collect();
      Element::section(
         "rules.part",
         "Rules",
         true,
         vec![Element::table("rules", "", columns, rows).growing()],
      )
      .growing()
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn set_transformation(&mut self, field: &str, value: Json) {
      let own = self.desk.project.transformation();
      let is_same = if field == LEARN_KEY {
         value.as_bool() == Some(learns(&own))
      } else {
         own.get(field).cloned().unwrap_or_default() == value
      };

      if !is_same {
         self.desk.edit("Set transformation", |project| {
            project.set_transformation(field, value)
         });
      }
   }

   fn set_cancel(&mut self, changed: &str, is_ticked: bool) {
      let own = self.desk.project.transformation();
      let is_kept = |trigger: &&str| {
         if *trigger == changed {
            is_ticked
         } else {
            let stops = own.entries(CANCEL_KEY);
            stops.iter().any(|own| own.as_text() == Some(*trigger))
         }
      };
      let stops: Vec<&str> = cancellable().into_iter().filter(is_kept).collect();
      let stops = if stops.is_empty() {
         Json::Null
      } else {
         Json::array(stops)
      };
      self.set_transformation(CANCEL_KEY, stops);
   }

   fn set_context(&mut self, name: &str, field: &str, value: Json) {
      self.desk.edit("Set context value", |project| {
         project.set_context(name, field, value)
      });
   }

   /// Takes typed values: two numbers are a range, anything else names. Names that move others are asked about.
   fn type_values(&mut self, name: &str, text: &str) {
      let parts = parts_of(text);
      let are_numbers = parts.iter().all(|part| {
         let digits = part.trim_start_matches('-');
         !digits.is_empty() && digits.bytes().all(|own| own.is_ascii_digit())
      });

      if !parts.is_empty() && are_numbers {
         return self.set_context(name, RANGE_KEY, Json::array(parts));
      }

      let values = if parts.is_empty() {
         Json::Null
      } else {
         Json::array(parts)
      };
      let asked = if values.is_null() {
         Json::Array(Vec::new())
      } else {
         values.clone()
      };

      match self.desk.project.context_order_warning(name, &asked) {
         Some(warning) => {
            let question = format!("{warning}\n\nChange them anyway?");
            self.desk.ask_yes(ASK_ANYWAY, "Context values", &question);
            self.waiting = Some((name.to_string(), values));
         }
         None => self.set_context(name, CONTEXT_VALUES_KEY, values),
      }
   }

   fn type_default(&mut self, name: &str, text: &str) {
      let text = text.trim();
      let value = match text.parse::<i64>() {
         Ok(value) => value.into(),
         Err(_) if text.is_empty() => Json::Null,
         Err(_) => text.into(),
      };
      self.set_context(name, DEFAULT_KEY, value);
   }

   fn ask_context(&mut self) {
      let elements = vec![
         Element::line("name", "Name (a lower-case identifier):", ""),
         Element::line("values", "Value names, comma separated (empty: a number):", ""),
      ];
      self
         .desk
         .ask(Ask::form(ASK_CONTEXT, "Add context value", "Add", elements));
   }

   fn switch_training(&mut self, is_on: bool) {
      if is_on == self.training.is_some() {
         return;
      }

      if !is_on {
         self
            .desk
            .edit("Training off", |project| project.disable_training());
         return;
      }

      if let Some(gain) = self.gains.first().cloned() {
         self
            .desk
            .edit("Training on", |project| project.enable_training(&gain));
      } else {
         self.desk.say(format!(
            "training: the ruleset has no formula taking ({}) (Logic > Rules)",
            GAIN_ARGUMENTS.join(", ")
         ));
         self.desk.touch();
      }
   }

   fn set_training(&mut self, field: &str, value: Json) {
      let Some(own) = &self.training else {
         return;
      };

      if own.get(field).cloned().unwrap_or_default() != value {
         self
            .desk
            .edit("Set training", |project| project.set_training(field, value));
      }
   }

   fn named_input(&mut self, id: &str, input: &Input) {
      let text = input.text().unwrap_or_default().trim();

      match id {
         BLOCKED_KEY | FORM_ROLE_KEY => {
            let value = chosen(text).map_or(Json::Null, Json::from);
            self.set_transformation(id, value);
         }
         LEARN_KEY => self.set_transformation(id, Json::Bool(input.flag())),
         "context.add" => self.ask_context(),
         "context.remove" => {
            let name = self.context.clone();
            self
               .desk
               .edit("Remove context value", |project| project.remove_context(&name));
         }
         "training" => self.switch_training(input.flag()),
         GAIN_KEY => self.set_training(id, text.into()),
         POINT_KEY => self.set_training(id, chosen(text).map_or(Json::Null, Json::from)),
         STAT_CAP_KEY | TOTAL_CAP_KEY => {
            if let Some(cap) = input.number() {
               self.set_training(id, cap.into());
            }
         }
         "open_formula" => {
            let gain = self.training.as_ref().and_then(|own| own.text(GAIN_KEY));
            self.desk.open_formula(gain.unwrap_or_default());
         }
         _ => {
            if let Some(trigger) = id.strip_prefix(CANCEL).and_then(|rest| rest.strip_prefix('.')) {
               self.set_cancel(trigger, input.flag());
            }
         }
      }
   }
}

/// Whether a transformed creature learns its new species' moves.
fn learns(transformation: &Json) -> bool {
   transformation
      .get(LEARN_KEY)
      .and_then(Json::as_bool)
      .unwrap_or(true)
}

impl Panel for TrainingPanel {
   fn id(&self) -> &'static str {
      "growth_training"
   }

   fn title(&self) -> String {
      "Growth & training".to_string()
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
         self.contexts = project.context_rows();
         self.training = project.training();
         self.gains = project.gain_formulas();
         self.points = project.training_points();
         self.most_of_stat = project.stat_cap_max();
         self.rules = project.growth_rules();
      }

      if !self.contexts.iter().any(|context| context.name == self.context) {
         self.context.clear();
      }
   }

   fn form(&self) -> Element {
      let middle = Element::group(
         Kind::Split,
         "middle",
         vec![
            column("middle.contexts", vec![self.context_table()]).growing(),
            column("middle.training", vec![self.training_form()]).growing(),
         ],
      );
      column(
         "growth_training",
         vec![
            Element::note("note", NOTE),
            self.transformation(),
            middle.growing(),
            self.rule_table(),
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id, &input) {
         (CONTEXTS, Input::Value(name)) => self.context = name.clone(),
         (CONTEXTS, Input::EditCell(name, VALUES_COLUMN, text)) => self.type_values(name, text),
         (CONTEXTS, Input::EditCell(name, DEFAULT_COLUMN, text)) => self.type_default(name, text),
         (YIELDS, Input::EditCell(stat, YIELD_COLUMN, field)) => {
            self.desk.edit("Training yield", |project| {
               project.set_yield_field(stat, chosen(field))
            });
         }
         _ => self.named_input(id, &input),
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      match id {
         ASK_CONTEXT => {
            let name = answer.value("name").unwrap_or_default();
            let values = parts_of(answer.value("values").unwrap_or_default());
            self.desk.edit("Add context value", |project| {
               project.add_context(name, &values, None, None)
            });
         }
         ASK_ANYWAY => {
            if let Some((name, values)) = self.waiting.take() {
               self.set_context(&name, CONTEXT_VALUES_KEY, values);
            }
         }
         _ => {}
      }
   }
}
