//! What a resource may be: its name, its scope and every one of its settings.

use super::*;

pub(super) fn check_scope(scope: &str) -> Outcome<()> {
   if !SCOPES.contains(&scope) {
      refuse!(
         "a resource's scope is one of {} (got {})",
         SCOPES.join(", "),
         repr_text(scope)
      );
   }

   Ok(())
}

impl BattleProject {
   pub(super) fn checked_resource_name(&self, name: &str, current: Option<&str>) -> Outcome<String> {
      let name = name.trim();

      if !is_lower_name(name) {
         refuse!(
            "a resource name is a lower-case identifier (got {})",
            repr_text(name)
         );
      }

      if Some(name) != current && self.resource_names(None).iter().any(|own| own == name) {
         refuse!("there is already a resource {}", repr_text(name));
      }

      Ok(name.to_string())
   }

   pub(super) fn checked_base(&self, field: &str, current: Option<&str>) -> Outcome<String> {
      let field = field.trim();

      if !is_lower_name(field) || MOVE_FIELDS.contains(&field) {
         let own: Vec<&str> = MOVE_FIELDS
            .into_iter()
            .filter(|field| *field != "editor")
            .collect();
         refuse!(
            "a base is a move field: a lower-case identifier that is none of the move's own fields ({}); got {}",
            own.join(", "),
            repr_text(field)
         );
      }

      let resources = self.listed_resources();
      let other = resources
         .iter()
         .find(|own| own.text(BASE) == Some(field) && own.text("name") != current);

      if let Some(other) = other {
         refuse!(
            "the resource {} reads the move field {} already",
            repr(other.get("name").unwrap_or(&Json::Null)),
            repr_text(field)
         );
      }

      Ok(field.to_string())
   }

   pub(super) fn refuse_unknown_stat(&self, stat: Option<&str>) -> Outcome<String> {
      let stats = self.stat_keys();

      match stat.filter(|stat| stats.iter().any(|own| own == stat)) {
         Some(stat) => Ok(stat.to_string()),
         None => refuse!(
            "a battler resource's maximum is a stat ({}); got {} (add the stat on the Stats page first)",
            stats.join(", "),
            repr(&stat.map(str::to_string).into())
         ),
      }
   }

   fn checked_resource_role(&self, own: &Json, key: &str, role: &Json) -> Outcome<Json> {
      let name = plain(own.get("name").unwrap_or(&Json::Null));
      let scope = own.text(SCOPE).unwrap_or_default();

      if key == RAISES && own.get(MAX).is_none_or(Json::is_null) {
         refuse!(
            "raises only change a max formula of ({}): give {name} a max formula first",
            formula_arguments(MAX).join(", ")
         );
      }

      let choices = self.resource_role_choices(scope, Some(&name));

      if !choices.iter().any(|own| role.as_text() == Some(own)) {
         let choices = if choices.is_empty() {
            "none: add one on the Record page".to_string()
         } else {
            choices.join(", ")
         };
         refuse!(
            "{key}: a record role of the layout fitting a {scope} pool and no other resource's ({choices})"
         );
      }

      let is_filled = || {
         let entries = self.generation_entries();
         entries.iter().any(|entry| entry.get("role") == Some(role))
      };

      if key == PERSIST && is_filled() {
         refuse!(
            "the generation list sets {}; a persisted pool's role is filled by the engine (remove those entries on \
             the Progression page first)",
            repr(role)
         );
      }

      Ok(role.clone())
   }

   fn checked_empty(&self, own: &Json, rule: &Json) -> Outcome<Json> {
      let rule = if rule.is_null() {
         NO_EMPTY
      } else {
         rule.as_text().unwrap_or_default()
      };

      if !EMPTY_RULES.contains(&rule) {
         refuse!("empty: one of {}", EMPTY_RULES.join(", "));
      }

      let pool = self.pool_stat();

      if rule == FAINT && (own.text(SCOPE) != Some(BATTLER) || own.text(STAT) != pool.as_deref()) {
         refuse!(
            "only a battler resource on the pool stat ({}) faints its battler",
            pool.as_deref().unwrap_or("None")
         );
      }

      if rule != FAINT && is_faint(own) {
         refuse!(
            "{} is the faint resource: make another resource the faint one instead",
            plain(own.get("name").unwrap_or(&Json::Null))
         );
      }

      Ok(rule.into())
   }

   /// The value of a field as it is written; null takes the field away.
   pub(super) fn checked_resource_value(&self, own: &Json, key: &str, value: &Json) -> Outcome<Json> {
      let name = own.text("name").unwrap_or_default();
      let text = value.as_text().unwrap_or_default();

      Ok(match key {
         LABEL if value.is_null() => Json::Null,
         LABEL => match text.trim() {
            "" => refuse!("label: a non-empty text"),
            text if text == name => Json::Null,
            text => text.into(),
         },
         STAT => {
            let stats = self.stat_keys();

            if !stats.iter().any(|own| value.as_text() == Some(own)) {
               refuse!("stat: one of {}", stats.join(", "));
            }

            let pool = self.pool_stat();

            if is_faint(own) && pool.as_deref() != Some(text) {
               refuse!(
                  "{name} is the faint resource: its maximum is the pool stat ({})",
                  pool.as_deref().unwrap_or("None")
               );
            }

            text.into()
         }
         BASE if value.is_null() => refuse!("a move resource always reads a base field"),
         BASE => self.checked_base(text, Some(name))?.into(),
         MAX if value.is_null() => {
            if own.get(RAISES).is_some_and(|raises| !raises.is_null()) {
               refuse!("{name}'s raises change its max formula: take the raises off first");
            }

            Json::Null
         }
         MAX => self.checked_formula(text, MAX)?.into(),
         RAISES | PERSIST if value.is_null() => Json::Null,
         RAISES | PERSIST => self.checked_resource_role(own, key, value)?,
         EMPTY => match self.checked_empty(own, value)? {
            rule if rule.as_text() == Some(NO_EMPTY) => Json::Null,
            rule => rule,
         },
         _ if value.is_null() => Json::Null,
         _ => self.checked_amount(value, REGEN, REGEN_RANGE)?,
      })
   }
}
