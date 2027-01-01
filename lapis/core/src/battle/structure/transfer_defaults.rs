//! What a stat gets that another game's record does not hold: a value for every role with one per stat.

use super::record::{object_form, whole_in};
use super::set_or_remove;
use crate::battle::project::BattleProject;
use crate::battle::rules::LAYOUT_KEY;
use crate::compilers::battle::layout::is_per_stat;
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// The layout's key of these values.
const DEFAULTS_KEY: &str = "transfer_defaults";

/// What a stat gets when the layout does not say.
const USUAL_VALUE: i64 = 0;

/// What a transfer gives a stat.
#[derive(Clone, Debug, PartialEq)]
pub struct TransferDefault {
   /// The stat.
   pub stat: String,
   /// The value of each role.
   pub values: Vec<(String, Json)>,
   /// Whether the layout names the stat.
   pub is_given: bool,
   /// Whether one value is written for every role.
   pub is_uniform: bool,
}

/// Changes the defaults of a layout that has some; empty ones go.
fn amend_defaults(project: &BattleProject, change: impl FnOnce(&mut Json)) {
   if !project
      .layout_value()
      .is_some_and(|layout| layout.has(DEFAULTS_KEY))
   {
      return;
   }

   project.amend(LAYOUT_KEY, |data| {
      let Some(layout) = data.get_mut(LAYOUT_KEY) else {
         return;
      };
      let Some(defaults) = layout.get_mut(DEFAULTS_KEY) else {
         return;
      };
      change(defaults);

      if defaults.as_object().is_none_or(|defaults| defaults.is_empty()) {
         layout.remove(DEFAULTS_KEY);
      }
   });
}

impl BattleProject {
   /// The roles of the layout with one value per stat.
   pub fn per_stat_roles_held(&self) -> Vec<String> {
      let mut roles = self.role_names();
      roles.retain(|role| is_per_stat(role));
      roles
   }

   fn given_defaults(&self) -> Json {
      let layout = self.layout_value().unwrap_or_default();
      let given = layout
         .get(DEFAULTS_KEY)
         .filter(|given| given.as_object().is_some());
      given.cloned().unwrap_or_else(|| Json::object([]))
   }

   /// What a transfer gives each stat another game does not have.
   pub fn transfer_defaults(&self) -> Vec<TransferDefault> {
      let given = self.given_defaults();
      let roles = self.per_stat_roles_held();
      let stats = self.stat_rows().into_iter();
      stats
         .map(|stat| {
            let own = given.get(&stat.name);
            let by_role = own.filter(|own| own.as_object().is_some());
            let uniform = own.and_then(Json::as_integer).unwrap_or(USUAL_VALUE);
            let value = |role: &String| match by_role {
               Some(values) => values.get(role).cloned().unwrap_or(USUAL_VALUE.into()),
               None => uniform.into(),
            };
            TransferDefault {
               values: roles.iter().map(|role| (role.clone(), value(role))).collect(),
               is_given: own.is_some(),
               is_uniform: by_role.is_none(),
               stat: stat.name,
            }
         })
         .collect()
   }

   /// The same in lines.
   pub fn transfer_default_lines(&self) -> Vec<String> {
      let defaults = self.transfer_defaults();
      let line = |default: &TransferDefault| {
         let values = default.values.iter();
         let values: Vec<String> = values
            .map(|(role, value)| format!("{role} {}", plain(value)))
            .collect();
         let values = if values.is_empty() {
            "no per-stat roles".to_string()
         } else {
            values.join(", ")
         };
         let usual = if default.is_given { "" } else { " (default)" };
         format!("{}: {values}{usual}", default.stat)
      };
      defaults.iter().map(line).collect()
   }

   /// Sets what a transfer gives a stat, for one role or all of them, inside a step of the battle; nothing puts the
   /// usual value back.
   pub fn set_transfer_default(&self, stat: &str, value: Option<&Json>, role: Option<&str>) -> Outcome<()> {
      if !self.stat_rows().iter().any(|own| own.name == stat) {
         refuse!("no stat {}", repr_text(stat));
      }

      let roles = self.per_stat_roles_held();

      if let Some(role) = role.filter(|role| !roles.iter().any(|own| own == role)) {
         refuse!(
            "{} is no per-stat role of the layout ({})",
            repr_text(role),
            super::listed(&roles)
         );
      }

      for own in roles.iter().filter(|own| role.is_none_or(|role| role == *own)) {
         if let Some(value) = value {
            let what = format!("{DEFAULTS_KEY}.{stat}.{own}");
            whole_in(value, 0, self.role_max(own), &what)?;
         }
      }

      let (party_size, move_slots) = (self.party_size(), self.move_slots());
      self.guarded_layout(|| {
         self.amend(LAYOUT_KEY, |data| {
            let layout = object_form(data, party_size, move_slots);
            let defaults = layout.object_or_new(DEFAULTS_KEY);
            let own = match role {
               None => value.cloned(),
               Some(role) => {
                  let mut by_role = match defaults.get(stat) {
                     Some(by_role @ Json::Object(_)) => by_role.clone(),
                     Some(uniform @ Json::Integer(_)) => {
                        let values = roles.iter().map(|role| (role.clone(), uniform.clone()));
                        Json::Object(values.collect())
                     }
                     _ => Json::object([]),
                  };
                  set_or_remove(&mut by_role, role, value.cloned());
                  let is_empty = by_role.as_object().is_none_or(|values| values.is_empty());
                  (!is_empty).then_some(by_role)
               }
            };
            set_or_remove(defaults, stat, own);

            if defaults.as_object().is_none_or(|defaults| defaults.is_empty()) {
               layout.remove(DEFAULTS_KEY);
            }
         });
         Ok(())
      })
   }

   /// A stat's new name in the values.
   pub(super) fn rename_stat_in_transfer(&self, old: &str, new: &str) {
      if self.given_defaults().has(old) {
         amend_defaults(self, |defaults| {
            if let Some(value) = defaults.remove(old) {
               defaults.set(new, value);
            }
         });
      }
   }

   /// Takes a stat out of the values.
   pub(super) fn drop_stat_from_transfer(&self, stat: &str) {
      if self.given_defaults().has(stat) {
         amend_defaults(self, |defaults| {
            defaults.remove(stat);
         });
      }
   }

   /// Takes a role out of the values.
   pub(super) fn drop_role_from_transfer(&self, role: &str) {
      amend_defaults(self, |defaults| {
         let Some(defaults) = defaults.as_object_mut() else {
            return;
         };
         defaults.retain(|_, values| {
            let is_named = values.as_object().is_some_and(|values| values.contains_key(role));
            values.remove(role);
            !is_named || values.as_object().is_some_and(|values| !values.is_empty())
         });
      });
   }
}
