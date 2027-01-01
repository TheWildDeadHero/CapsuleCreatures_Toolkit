//! The statements the block view offers, filled in with the battle's first names.

use super::effect_lists::NameLists;
use super::project::BattleProject;
use crate::compilers::effects::format_id;
use crate::compilers::effects::primitives::{Argument, PRIMITIVES};

/// The slot for the first resource of moves.
const MOVE_RESOURCES_SLOT: &str = "move_resources";

/// The group of the statements without a template of their own.
const MORE_GROUP: &str = "More actions";

/// What templates made from a statement's arguments name.
const TEMPLATE_SUBJECT: &str = "holder";
const TEMPLATE_SIDE: &str = "side(holder)";
const TEMPLATE_VALUE: &str = "1";

/// The templates by group: a label, and a text where "{LIST}" stands for the first name of a list.
const PALETTE: [(&str, &[(&str, &str)]); 8] = [
   (
      "Control",
      &[
         ("if", "if holder.alive {}"),
         ("if / else", "if holder.alive {} else {}"),
         ("chance", "chance 1/2 {}"),
         ("odds", "if odds(1, 2) {}"),
         ("repeat", "repeat 2 max 2 {}"),
         ("for each", "for each in foes(holder) {}"),
      ],
   ),
   (
      "Values",
      &[
         ("let", "let n = 0;"),
         ("assign", "holder.counter({volatiles}) = 1;"),
      ],
   ),
   (
      "Actions",
      &[
         ("damage", "damage;"),
         ("damage_hp", "damage_hp target 1;"),
         ("heal", "heal holder 1;"),
         ("inflict", "inflict target {statuses};"),
         ("cure", "cure holder;"),
         ("stage", "stage target {stages} -1;"),
         ("volatile on", "vol_on target {volatiles};"),
         ("volatile off", "vol_off target {volatiles};"),
         ("weather", "weather {weathers} 5;"),
         ("switch", "switch holder;"),
         ("lock", "lock user;"),
         ("unlock", "unlock user;"),
         ("use move", "use_move user {moves};"),
         ("consume item", "consume_item holder;"),
         ("set types", "set_types holder {types};"),
         ("restore", "restore holder {resources};"),
         ("raise", "raise holder {move_resources} 1;"),
         ("stage (silent)", "stage target {stages} -1 silent;"),
         ("reset stages", "reset_stages target;"),
         ("delay", "delay target dealt 2;"),
         ("reward", "reward 1;"),
         ("end battle", "end_battle;"),
         ("delay hit", "delay_hit target 2 {delayed_hits};"),
         (
            "use move unless",
            "use_move user user.targeted_by unless {move_flags};",
         ),
      ],
   ),
   (
      "Results",
      &[
         ("modify", "modify by 1.5;"),
         ("immune", "immune;"),
         ("block", "block;"),
         ("absorb", "absorb;"),
         ("stop", "stop;"),
         ("fail", "fail;"),
         ("return", "return;"),
         ("yield", "yield;"),
         ("ask", "ask switch_target holder into picked;"),
      ],
   ),
   (
      "Presentation",
      &[
         ("text", "text {texts};"),
         ("say", "say {messages} at holder;"),
         ("announce", "announce;"),
         ("cue", "cue {cues};"),
      ],
   ),
   (
      "Growth",
      &[
         ("form", "form holder {forms};"),
         ("transform", "transform holder;"),
         ("train", "train holder {stats} 1;"),
      ],
   ),
   (
      "Field",
      &[
         ("start field effect", "field_effect start {field_effects} 100;"),
         ("encounter rate", "encounter_rate 3 2;"),
         ("encounter levels", "encounter_levels 1 1;"),
         ("level bias", "encounter_level_bias 1;"),
         ("skip below", "encounter_skip_below holder.level;"),
         ("prefer type", "encounter_type {types} 1 2;"),
         ("reroll", "encounter_reroll;"),
         ("step effect runs", "if field.step_effect == {step_effects} {}"),
         ("lose resource", "holder.resource({resources}) -= 1;"),
      ],
   ),
   (
      "Combination",
      &[
         ("method runs", "if field.combine_method == {combine_methods} {}"),
         (
            "item given",
            "if field.combine_item({combine_items}) == {items} {}",
         ),
         ("inherit", "inherit {roles} from input.1;"),
         ("inherit pick", "inherit_pick {roles} 3;"),
         ("inherit odds", "inherit_odds {roles} from input.1 1 2;"),
         ("inherit add", "inherit_add {roles} 1;"),
         ("refuse", "fail;"),
      ],
   ),
];

/// A statement to insert.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
   /// Its group.
   pub group: &'static str,
   /// What it is called.
   pub label: String,
   /// Its text; nothing when the battle has no name for it.
   pub text: Option<String>,
}

/// A template made from the arguments a statement needs; optional ones are left out.
fn generated_template(word: &str, arguments: &[(&str, Argument)]) -> String {
   let mut text = word.to_string();

   for (_, argument) in arguments {
      let part = match argument {
         Argument::Subject => TEMPLATE_SUBJECT.to_string(),
         Argument::Side => TEMPLATE_SIDE.to_string(),
         Argument::Id(list) => format!("{{{list}}}"),
         Argument::Expression | Argument::Expressions => TEMPLATE_VALUE.to_string(),
         _ => continue,
      };
      text.push(' ');
      text.push_str(&part);
   }

   text + ";"
}

/// A template with the first names in it; nothing when a list it needs is empty.
fn filled(template: &str, lists: &NameLists) -> Option<String> {
   let mut text = template.to_string();

   for (list, names) in lists {
      let slot = format!("{{{list}}}");

      if text.contains(&slot) {
         text = text.replace(&slot, &format_id(names.first()?));
      }
   }

   Some(text)
}

/// The statement of a template.
fn first_word(template: &str) -> &str {
   let word = template.split(' ').next().unwrap_or_default();
   word.trim_end_matches(';')
}

impl BattleProject {
   /// Every statement the block view offers.
   pub fn statement_templates(&self) -> Vec<Template> {
      let mut lists = self.logic_name_lists();
      lists.insert(MOVE_RESOURCES_SLOT.to_string(), self.move_resource_names());
      let written = PALETTE
         .iter()
         .flat_map(|(group, templates)| templates.iter().map(|(label, text)| (*group, *label, *text)));
      let mut templates: Vec<Template> = written
         .clone()
         .map(|(group, label, text)| Template {
            group,
            label: label.to_string(),
            text: filled(text, &lists),
         })
         .collect();
      let has_template = |word: &str| written.clone().any(|(.., text)| first_word(text) == word);
      let more = PRIMITIVES.iter().filter(|(word, _)| !has_template(word));
      templates.extend(more.map(|(word, arguments)| Template {
         group: MORE_GROUP,
         label: word.replace('_', " "),
         text: filled(&generated_template(word, arguments), &lists),
      }));
      templates
   }
}
