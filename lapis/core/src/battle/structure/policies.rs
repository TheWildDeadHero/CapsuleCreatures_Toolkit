//! How creatures learn moves, and who gets experience.

use crate::battle::project::BattleProject;
use crate::compilers::battle::progression::{
   DEFAULT_MOVE_RULES, EXP_OUTSIDERS, EXP_RECEIVERS, EXP_SHARES, LEARN_ON_FULL, compile_exp_policy,
   compile_learn,
};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// How refusals of a record that does not compile read.
pub(super) const LAYOUT_PROBLEM: &str = "the record layout does not compile (see the Record page)";

/// How the engine's messages name the battle here.
pub(super) const BATTLE_PLACE: &str = "battle";

/// Rules a structure has a word for each part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
   /// How creatures learn moves.
   Learn,
   /// Who gets experience.
   Experience,
}

/// One setting of a policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySetting {
   /// Its key.
   pub key: &'static str,
   /// Its words.
   pub words: &'static [&'static str],
   /// What the engine takes when a game says nothing; nothing where the game has to say it.
   pub default: Option<&'static str>,
}

const LEARN_SETTINGS: [PolicySetting; 2] = [
   PolicySetting {
      key: "on_full",
      words: &LEARN_ON_FULL,
      default: Some(LEARN_ON_FULL[0]),
   },
   PolicySetting {
      key: "default_moves",
      words: &DEFAULT_MOVE_RULES,
      default: None,
   },
];

const EXPERIENCE_SETTINGS: [PolicySetting; 3] = [
   PolicySetting {
      key: "share",
      words: &EXP_SHARES,
      default: None,
   },
   PolicySetting {
      key: "receivers",
      words: &EXP_RECEIVERS,
      default: Some(EXP_RECEIVERS[0]),
   },
   PolicySetting {
      key: "outsider",
      words: &EXP_OUTSIDERS,
      default: Some(EXP_OUTSIDERS[0]),
   },
];

/// A setting with what a structure says.
#[derive(Clone, Debug, PartialEq)]
pub struct PolicyRow {
   /// The setting.
   pub setting: PolicySetting,
   /// The word that counts; null for one the game has to say and does not.
   pub value: Json,
   /// Whether the word is the engine's.
   pub is_default: bool,
}

impl Policy {
   /// Both.
   pub const ALL: [Self; 2] = [Self::Learn, Self::Experience];

   /// The structure's key of it.
   pub fn key(self) -> &'static str {
      match self {
         Self::Learn => "learn",
         Self::Experience => "exp_policy",
      }
   }

   /// Its settings.
   pub fn settings(self) -> &'static [PolicySetting] {
      match self {
         Self::Learn => &LEARN_SETTINGS,
         Self::Experience => &EXPERIENCE_SETTINGS,
      }
   }
}

/// The settings of both policies by their full names, as refusals list them.
fn setting_names() -> String {
   let names = Policy::ALL.into_iter().flat_map(|policy| {
      let settings = policy.settings().iter();
      settings.map(move |setting| format!("{}.{}", policy.key(), setting.key))
   });
   names.collect::<Vec<_>>().join(", ")
}

impl BattleProject {
   /// The settings of a policy with what counts.
   pub fn policy(&self, policy: Policy) -> Vec<PolicyRow> {
      let given = self.value(policy.key());
      let row = |setting: &PolicySetting| {
         let own = given.as_ref().and_then(|given| given.get(setting.key));
         PolicyRow {
            setting: *setting,
            value: own
               .cloned()
               .unwrap_or(setting.default.map(Json::from).unwrap_or_default()),
            is_default: own.is_none() && setting.default.is_some(),
         }
      };
      policy.settings().iter().map(row).collect()
   }

   /// Compiles a policy on its own.
   pub fn check_policy(&self, policy: Policy) -> Outcome<()> {
      let source = self.value(policy.key()).map(|source| source.clone());

      if policy == Policy::Learn {
         compile_learn(source.as_ref(), BATTLE_PLACE)?;
         return Ok(());
      }

      match self.compile_record() {
         Ok(layout) => compile_exp_policy(source.as_ref(), &layout, BATTLE_PLACE).map(|_| ()),
         Err(_) => refuse!("{LAYOUT_PROBLEM}"),
      }
   }

   /// Sets one word of a policy; nothing puts the engine's own back.
   pub fn set_policy(&self, policy: Policy, key: &str, value: Option<&str>) -> Outcome<()> {
      let name = format!("{}.{key}", policy.key());
      let Some(setting) = policy.settings().iter().find(|setting| setting.key == key) else {
         refuse!(
            "no progression setting {} ({})",
            repr_text(&name),
            setting_names()
         );
      };
      let words = setting.words.join(", ");

      match value {
         Some(value) if !setting.words.contains(&value) => {
            refuse!("{name}: one of {words}, got {}", repr_text(value));
         }
         None if setting.default.is_none() => {
            refuse!("{name} has no engine default: the game states it ({words})");
         }
         _ => {}
      }

      let was_fine = self.check_policy(policy).is_ok();
      self.amend(policy.key(), |data| {
         let own = data.object_or_new(policy.key());

         match value {
            Some(value) => own.set(key, value),
            None => {
               own.remove(key);

               if !own.is_true() {
                  data.remove(policy.key());
               }
            }
         }
      });

      if was_fine {
         self.check_policy(policy)?;
      }

      Ok(())
   }
}
