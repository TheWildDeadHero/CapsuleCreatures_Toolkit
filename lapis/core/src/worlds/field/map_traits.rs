//! What a map says to field actions and fades: its darkness, its tags, whether it is outdoors and its kind.

use super::darkness;
use super::names::{KIND_KEY, NameList, TAGS_KEY};
use crate::compilers::map_compiler;
use crate::error::Outcome;
use crate::json::Json;

const DARKNESS_KEY: &str = "darkness";
const ESCAPE_KEY: &str = "escape_point";

/// How messages name the map.
const WHERE: &str = "map";

/// A map's traits as an editor shows them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapTraits {
   /// How dark it is on entering; 0 is lit.
   pub darkness: i64,
   /// Its tags.
   pub tags: Vec<String>,
   /// Whether a warp from it sets the place an escape returns to.
   pub is_escape_point: bool,
   /// Its kind.
   pub kind: Option<String>,
}

impl MapTraits {
   /// Reads them; what is wrong counts as not given.
   pub fn of(map: &Json) -> Self {
      let tags = map.entries(TAGS_KEY).iter().filter_map(Json::as_text);
      Self {
         darkness: map.integer(DARKNESS_KEY).unwrap_or_default(),
         tags: tags.map(str::to_string).collect(),
         is_escape_point: map.get(ESCAPE_KEY) == Some(&Json::Bool(true)),
         kind: map.text(KIND_KEY).map(str::to_string),
      }
   }

   /// Whether the map says anything.
   pub fn is_plain(&self) -> bool {
      *self == Self::default()
         || (self.kind.as_deref() == Some("")
            && self.darkness == 0
            && self.tags.is_empty()
            && !self.is_escape_point)
   }
}

fn put(map: &mut Json, key: &str, value: Option<Json>) {
   match value {
      Some(value) => map.set(key, value),
      None => {
         map.remove(key);
      }
   }
}

fn check(map: &Json, world: &Json) -> Outcome<()> {
   let tags = NameList::MapTags.of(world);
   map_compiler::check_field_traits(map, &tags, darkness::darkest(world), WHERE)
}

/// Sets how dark a map is on entering.
pub fn set_darkness(map: &mut Json, world: &Json, level: i64) -> Outcome<()> {
   put(map, DARKNESS_KEY, (level != 0).then(|| level.into()));
   check(map, world)
}

/// Sets a map's tags.
pub fn set_tags(map: &mut Json, world: &Json, tags: &[String]) -> Outcome<()> {
   put(
      map,
      TAGS_KEY,
      (!tags.is_empty()).then(|| Json::array(tags.iter().cloned())),
   );
   check(map, world)
}

/// Sets whether a map is an escape point.
pub fn set_escape_point(map: &mut Json, world: &Json, is_one: bool) -> Outcome<()> {
   put(map, ESCAPE_KEY, is_one.then_some(Json::Bool(true)));
   check(map, world)
}

/// Sets a map's kind.
pub fn set_kind(map: &mut Json, world: &Json, kind: Option<&str>) -> Outcome<()> {
   put(
      map,
      KIND_KEY,
      kind.filter(|kind| !kind.is_empty()).map(Json::from),
   );
   map_compiler::read_kind(map, &NameList::MapKinds.of(world), WHERE)?;
   Ok(())
}
