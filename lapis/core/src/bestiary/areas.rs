//! Changes of the areas: the groups of the world's maps.

use indexmap::IndexMap;

use super::overrides::{ADD_KEY, REMOVE_KEY, tidy_override};
use super::reading::ItemKind;
use super::{Bestiary, already, clean, drop_from};
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// The parameters whose values name areas.
fn area_parameters(data: &Json) -> Vec<String> {
   let parameters = data.entries("parameters").iter();
   let naming = parameters.filter(|own| match own.text("kind") {
      Some("area") => true,
      Some("list") => own.text("of") == Some("area"),
      _ => false,
   });
   naming
      .filter_map(|own| own.text("name"))
      .map(str::to_string)
      .collect()
}

/// Whether a value is an area or a list with it.
fn names_area(value: Option<&Json>, area: &str) -> bool {
   match value {
      Some(Json::Array(areas)) => areas.iter().any(|own| own.as_text() == Some(area)),
      Some(value) => value.as_text() == Some(area),
      None => false,
   }
}

/// Renames an area in a value. Gives how many places followed: a list is one.
fn rename_area_in(value: Option<&mut Json>, old: &str, new: &str) -> usize {
   if !names_area(value.as_deref(), old) {
      return 0;
   }

   match value {
      Some(Json::Array(areas)) => super::rename_in(Some(areas), old, new),
      Some(value) => *value = new.into(),
      None => {}
   }

   1
}

impl Bestiary {
   /// Adds an area of some maps.
   pub fn add_area(&self, name: &str, maps: &[String]) -> Outcome<()> {
      let name = clean(name, "area")?;

      if self.has(ItemKind::Area, &name) {
         return already("an area", &name);
      }

      self.change(&format!("Add area {name}"), |data| {
         data.list_or_new("areas").push(Json::object([
            ("name", name.as_str().into()),
            ("maps", Json::array(maps.iter().map(String::as_str))),
         ]));
         Ok(())
      })
   }

   /// The values and defaults that name an area.
   fn area_users(&self, name: &str) -> Vec<String> {
      let data = self.document().data();
      let naming = area_parameters(&data);
      let mut users = Vec::new();

      for (entry, given) in data.get("values").and_then(Json::as_object).into_iter().flatten() {
         let used = naming
            .iter()
            .filter(|parameter| names_area(given.get(parameter), name));
         users.extend(used.map(|parameter| format!("{entry} {parameter}")));
      }

      for parameter in data.entries("parameters") {
         let own = parameter.text("name").unwrap_or_default();

         if naming.iter().any(|naming| naming == own) && names_area(parameter.get("default"), name) {
            users.push(format!("parameter {own} default"));
         }
      }

      users
   }

   /// Removes an area and its places in habitat changes. It is refused while a value names it.
   pub fn remove_area(&self, name: &str) -> Outcome<()> {
      self.item(ItemKind::Area, name)?;
      let users = self.area_users(name);

      if !users.is_empty() {
         refuse!("area {} is still used by: {}", repr_text(name), users.join(", "));
      }

      let habitat = self.habitat_name();
      self.change(&format!("Remove area {name}"), |data| {
         data
            .list_or_new("areas")
            .retain(|area| area.text("name") != Some(name));
         let Some(habitat) = &habitat else {
            return Ok(());
         };
         let values = data.object_or_new("values").as_object();
         let entries: Vec<String> = values
            .into_iter()
            .flat_map(|values| values.keys().cloned())
            .collect();

         for entry in entries {
            let given = data.object_or_new("values").get_mut(&entry);

            if let Some(own) = given.and_then(|given| given.get_mut(habitat)) {
               drop_from(own.list_mut(ADD_KEY), name);
               drop_from(own.list_mut(REMOVE_KEY), name);
               tidy_override(data, &entry, habitat);
            }
         }

         Ok(())
      })
   }

   /// Renames an area, which the values, defaults and habitat changes follow. Gives how many places did.
   pub fn rename_area(&self, old: &str, new: &str) -> Outcome<usize> {
      let new = clean(new, "area")?;
      self.item(ItemKind::Area, old)?;

      if new == old {
         return Ok(0);
      }

      if self.has(ItemKind::Area, &new) {
         return already("an area", &new);
      }

      let habitat = self.habitat_name();
      self.change(&format!("Rename area {old}"), |data| {
         let naming = area_parameters(data);
         let mut count = 0;
         ItemKind::Area.item(data, old)?.set("name", new.as_str());

         for parameter in data.list_mut("parameters").into_iter().flatten() {
            if naming.iter().any(|own| parameter.text("name") == Some(own)) {
               count += rename_area_in(parameter.get_mut("default"), old, &new);
            }
         }

         let values = data.object_or_new("values").as_object_mut();

         for given in values.into_iter().flat_map(|values| values.values_mut()) {
            for parameter in &naming {
               count += rename_area_in(given.get_mut(parameter), old, &new);
            }

            if let Some(own) = habitat.as_ref().and_then(|habitat| given.get_mut(habitat)) {
               count += rename_area_in(own.get_mut(ADD_KEY), old, &new);
               count += rename_area_in(own.get_mut(REMOVE_KEY), old, &new);
            }
         }

         Ok(count)
      })
   }

   /// Moves an area up or down. Gives its place.
   pub fn move_area(&self, name: &str, by: i64) -> Outcome<usize> {
      self.move_item(ItemKind::Area, name, by)
   }

   /// The maps of an area.
   pub fn area_maps(&self, name: &str) -> Outcome<Vec<String>> {
      Ok(self
         .item(ItemKind::Area, name)?
         .entries("maps")
         .iter()
         .map(plain)
         .collect())
   }

   /// Sets the maps of an area, each once.
   pub fn set_area_maps(&self, name: &str, maps: &[String]) -> Outcome<()> {
      self.item(ItemKind::Area, name)?;
      let distinct: indexmap::IndexSet<&str> = maps.iter().map(String::as_str).collect();
      self.change(&format!("Area {name} maps"), |data| {
         ItemKind::Area
            .item(data, name)?
            .set("maps", Json::array(distinct));
         Ok(())
      })
   }

   /// Puts a map in an area or takes it out.
   pub fn set_area_map(&self, name: &str, map: &str, is_in: bool) -> Outcome<()> {
      let mut maps = self.area_maps(name)?;
      let had = maps.iter().any(|own| own == map);

      if is_in && !had {
         maps.push(map.to_string());
      } else if !is_in {
         maps.retain(|own| own != map);
      }

      self.set_area_maps(name, &maps)
   }

   /// The areas each map of the world is in.
   pub fn areas_of_maps(&self) -> IndexMap<String, Vec<String>> {
      let mut found: IndexMap<String, Vec<String>> = self
         .map_names()
         .into_iter()
         .map(|map| (map, Vec::new()))
         .collect();

      for area in self.items(ItemKind::Area) {
         let name = area.get("name").map_or("None".to_string(), plain);

         for map in area.entries("maps") {
            found.entry(plain(map)).or_default().push(name.clone());
         }
      }

      found
   }
}
