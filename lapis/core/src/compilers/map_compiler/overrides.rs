//! The sets of cells that replace a map's own while the game says so.

use super::*;

fn read_persist(given: &Json, set: &mut OverrideSet, at: &str) -> Outcome<()> {
   let Some(persist) = given.get("persist") else {
      return Ok(());
   };
   check_keys(Some(persist), PERSIST_KEYS, at)?;
   let (is_flag, is_var) = (persist.has("flag"), persist.has("var"));

   if is_flag == is_var || persist.has("value") != is_var {
      refuse!("{at}: needs a flag, or a var and a value");
   }

   set.persist = if is_flag { "flag" } else { "var" };

   if is_var {
      set.value = integer(
         persist.get("value"),
         OVERRIDE_VALUES.0,
         OVERRIDE_VALUES.1,
         &format!("{at} value"),
      )?;

      if set.value == 0 {
         refuse!("{at}: the value must not be 0 (clearing the set writes 0)");
      }
   }

   let Some(name) = persist.text(set.persist) else {
      refuse!("{at}: {} must be text", set.persist);
   };
   set.persist_name = Some(name.to_string());
   Ok(())
}

impl<'a> MapCompiler<'a> {
   pub(super) fn read_override_sets(&self, chunks: &HashMap<Cell, usize>) -> Outcome<Vec<OverrideSet>> {
      let message = format!("{}: override_sets lists up to {MAX_OVERRIDE_SETS} sets", self.at);
      let listed = list(self.map, "override_sets", &message)?;

      if listed.len() > MAX_OVERRIDE_SETS {
         refuse!("{message}");
      }

      let mut sets: Vec<OverrideSet> = Vec::new();

      for (i, given) in listed.iter().enumerate() {
         let at = format!("{} override set {i}", self.at);
         check_keys(Some(given), OVERRIDE_SET_KEYS, &at)?;
         let is_new = |name: &&str| is_identifier(name) && !sets.iter().any(|other| other.name == **name);
         let Some(name) = given.text("name").filter(is_new) else {
            refuse!("{at}: needs a unique name (letters, digits, '_')");
         };
         let mut set = OverrideSet {
            name: name.to_string(),
            persist: "map",
            persist_name: None,
            value: 0,
            cells: Vec::new(),
         };
         read_persist(given, &mut set, &format!("{at} persist"))?;

         if given.entries("cells").is_empty() {
            refuse!("{at}: cells lists the cells it changes");
         }

         for (k, value) in given.entries("cells").iter().enumerate() {
            let at = format!("{at} cell {k}");
            let change = self.read_override_cell(value, chunks, &at)?;

            if set
               .cells
               .iter()
               .any(|other| other.cell == change.cell && other.layer == change.layer)
            {
               let Cell { x, y } = change.cell;
               refuse!("{at}: the set changes {x},{y} layer {} twice", change.layer);
            }

            set.cells.push(change);
         }

         sets.push(set);
      }

      Ok(sets)
   }

   fn read_override_cell(
      &self,
      given: &Json,
      chunks: &HashMap<Cell, usize>,
      at: &str,
   ) -> Outcome<OverrideCell> {
      check_keys(Some(given), OVERRIDE_CELL_KEYS, at)?;
      let [x, y] = given.entries("cell") else {
         refuse!("{at}: cell must be [x, y]");
      };
      let cell = Cell::new(
         integer(Some(x), MIN_COORDINATE, MAX_COORDINATE, at)? as i32,
         integer(Some(y), MIN_COORDINATE, MAX_COORDINATE, at)? as i32,
      );

      if !chunks.contains_key(&map_cells::chunk_of(cell)) {
         refuse!("{at}: {},{} is outside the map's chunks", cell.x, cell.y);
      }

      let count = self.layers.len();
      let note = if count > 0 {
         format!("the map has {count} layers")
      } else {
         "the map has no layers".to_string()
      };
      let first = Json::from(0);
      let layer = given.get("layer").or(if count > 0 { Some(&first) } else { None });
      let layer = integer(layer, 0, count as i64 - 1, &format!("{at} layer ({note})"))? as usize;

      if given.has("metatile") == given.has("entries") {
         refuse!("{at}: needs a metatile (or null) or four entries");
      }

      if given.has("entries") {
         let entries = given.entries("entries");

         if entries.len() != METATILE_TILES {
            refuse!("{at}: entries are {METATILE_TILES} map entries");
         }

         let at = format!("{at} entries");
         let entries = entries
            .iter()
            .map(|entry| integer(Some(entry), 0, MAX_ENTRY, &at));
         return Ok(OverrideCell {
            cell,
            layer,
            look: OverrideLook::Entries(entries.collect::<Outcome<_>>()?),
         });
      }

      let Some(metatile) = given.given("metatile") else {
         return Ok(OverrideCell {
            cell,
            layer,
            look: OverrideLook::Metatile(NO_METATILE),
         });
      };
      let Some(index) = self
         .dictionary
         .iter()
         .position(|name| metatile.as_text() == Some(name))
      else {
         refuse!(
            "{at}: metatile {} is not in the map's metatiles",
            shown(Some(metatile))
         );
      };
      Ok(OverrideCell {
         cell,
         layer,
         look: OverrideLook::Metatile(index as u16),
      })
   }
}
