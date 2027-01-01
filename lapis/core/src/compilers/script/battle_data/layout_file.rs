//! A record layout on its own (capsule.record-layout/1): what a game without battle data names.

use std::path::Path;

use super::super::super::battle::common::check_keys;
use super::super::super::battle::layout::{Layout, LayoutLimits, compile_layout};
use super::super::super::battle::limits::platform_limits;
use super::super::super::field_placeholders::{RecordRole, RecordRoles};
use super::super::surroundings;
use crate::error::{Outcome, StudioError};
use crate::json::Json;
use crate::refuse;

/// The file's schema.
const SCHEMA: &str = "capsule.record-layout/1";

/// The keys of the file.
const KEYS: [&str; 4] = ["schema", "editor", "stats", "monster_layout"];

/// The platform whose limits apply, the most generous one: the layout's own compile checks the game's.
const PLATFORM: &str = "default";

/// Reads the roles of a record layout file.
pub fn load_layout_file(path: &Path) -> Outcome<RecordRoles> {
   let at = path.display().to_string();
   let data = surroundings::load(path).map_err(|e| StudioError::new(format!("{at}: {}", e.message())))?;
   check_keys(&data, &KEYS, &at)?;

   if data.text("schema") != Some(SCHEMA) {
      refuse!("{at}: schema must be {SCHEMA}");
   }

   let stats = data.get("stats").and_then(Json::as_array);
   let stats = stats.filter(|stats| !stats.is_empty() && stats.iter().all(|stat| stat.as_text().is_some()));
   let Some(stats) = stats else {
      refuse!("{at}: stats must list the stat names (the per-stat roles' elements)");
   };
   let platform = platform_limits(Some(PLATFORM))?;
   let stat_count = stats.len() as i64;

   if stat_count > platform.stats {
      refuse!(
         "{at}: {stat_count} stats, this platform's engine holds at most {}",
         platform.stats
      );
   }

   let limits = LayoutLimits {
      record_bytes: platform.record_bytes,
      party_size: platform.party_size,
      stat_count,
      status_count: 0,
      is_battle: false,
   };
   let layout = compile_layout(
      data.get("monster_layout"),
      &format!("{at}: monster_layout"),
      &limits,
   )?;
   Ok(roles_of(&layout))
}

/// The stored roles of a compiled layout.
fn roles_of(layout: &Layout) -> RecordRoles {
   let stored = layout.roles.iter().filter_map(|name| {
      let shape = layout.role(name)?;
      let role = RecordRole {
         id: shape.id as u32,
         width: shape.width as u32,
         count: shape.count as usize,
      };
      Some((name.clone(), role))
   });
   RecordRoles {
      roles: stored.collect(),
      party_size: layout.party_size,
   }
}
