//! The numbers a game gives its species, which derived roles, rules and effect logic read.

use super::species_field_places::{
   follow_combinations, follow_eggs, follow_expressions, follow_generation, follow_recruit_rate,
   follow_value, follow_yields,
};
use super::{PLACE, moved_place, place_in, set_or_remove};
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::battle::renames::{Renaming, records_of, shown_name};
use crate::compilers::battle::common::is_lower_name;
use crate::compilers::battle::content::{MAX_SPECIES_FIELD_BITS, MAX_SPECIES_FIELDS, compile_species_fields};
use crate::compilers::battle::progression::SPECIES_PREFIX;
use crate::error::Outcome;
use crate::json::{self, Json, plain, repr, repr_text};
use crate::refuse;

/// The structure's key of the fields, and the list effect logic names them from.
pub const SPECIES_FIELDS_KEY: &str = "species_fields";

/// A species' key of its values.
pub const SPECIES_VALUES_KEY: &str = "fields";

const WIDTH_KEY: &str = "width";
const DEFAULT_KEY: &str = "default";
const VALUES_KEY: &str = "values";

/// The properties of a field that can be set.
pub const FIELD_PROPERTIES: [&str; 2] = [WIDTH_KEY, DEFAULT_KEY];

/// What a species has that gives no value, when the field states none.
const UNSTATED_DEFAULT: i64 = 0;

/// What a rename in the effect logic is called.
const RENAME_LABEL: &str = "Rename species field";

/// The mark before a line's number in places of effect logic.
const LINE_LABEL: &str = " line ";

/// A field of the species.
#[derive(Clone, Debug, PartialEq)]
pub struct SpeciesField {
   /// Its name.
   pub name: String,
   /// Its bits, as written.
   pub width: Json,
   /// The highest value.
   pub highest: i64,
   /// The value of species that give none.
   pub default: Json,
   /// Whether the field states that.
   pub is_default_stated: bool,
   /// The names of its values, from 0.
   pub values: Vec<String>,
}

/// A field with what uses it.
#[derive(Clone, Debug, PartialEq)]
pub struct SpeciesFieldRow {
   /// The field.
   pub field: SpeciesField,
   /// How many species give their own value.
   pub species: usize,
   /// What reads it.
   pub readers: Vec<String>,
}

/// A species' value of a field.
#[derive(Clone, Debug, PartialEq)]
pub struct SpeciesFieldValue {
   /// The field.
   pub field: SpeciesField,
   /// The value.
   pub value: Json,
   /// Whether the species gives it.
   pub is_own: bool,
}

/// The highest value of a width.
fn highest_of(width: &Json) -> i64 {
   let width = width
      .as_integer()
      .filter(|width| (1..=MAX_SPECIES_FIELD_BITS).contains(width));
   (1 << width.unwrap_or(MAX_SPECIES_FIELD_BITS)) - 1
}

/// Refuses a number that does not fit; words pass.
fn check_value(value: &Json, width: &Json, what: &str) -> Outcome<()> {
   let highest = highest_of(width);
   let fits = value
      .as_integer()
      .is_some_and(|value| (0..=highest).contains(&value));

   if value.as_text().is_none() && !fits {
      refuse!(
         "{what}: 0 to {highest} ({} bits), got {}",
         plain(width),
         repr(value)
      );
   }

   Ok(())
}

fn check_width(width: &Json) -> Outcome<()> {
   let fits = width
      .as_integer()
      .is_some_and(|width| (1..=MAX_SPECIES_FIELD_BITS).contains(&width));

   if !fits {
      refuse!(
         "a species field is 1 to {MAX_SPECIES_FIELD_BITS} bits wide, got {}",
         repr(width)
      );
   }

   Ok(())
}

/// The value words of a field as refusals list them.
fn listed_values(values: &[String]) -> String {
   if values.is_empty() {
      "none named".to_string()
   } else {
      values.join(", ")
   }
}

/// Places in effect logic without their lines, each owner once.
pub(in crate::battle) fn per_owner(places: &[String]) -> Vec<String> {
   let mut owners: Vec<String> = Vec::new();

   for place in places {
      let owner = place
         .rsplit_once(LINE_LABEL)
         .map_or(place.as_str(), |(owner, _)| owner);

      if !owners.iter().any(|known| known == owner) {
         owners.push(owner.to_string());
      }
   }

   owners
}

impl BattleProject {
   /// The fields of the species.
   pub fn species_fields(&self) -> Vec<SpeciesField> {
      let entries = self.list(SPECIES_FIELDS_KEY);
      let read = |entry: &Json| {
         let width = entry.get(WIDTH_KEY).cloned().unwrap_or_default();
         let values = entry.entries(VALUES_KEY).iter().filter_map(Json::as_text);
         Some(SpeciesField {
            name: entry.text("name")?.to_string(),
            highest: highest_of(&width),
            width,
            default: entry.get(DEFAULT_KEY).cloned().unwrap_or(UNSTATED_DEFAULT.into()),
            is_default_stated: entry.has(DEFAULT_KEY),
            values: values.map(str::to_string).collect(),
         })
      };
      entries.iter().filter_map(read).collect()
   }

   /// The names of the fields.
   pub fn species_field_names(&self) -> Vec<String> {
      self
         .species_fields()
         .into_iter()
         .map(|field| field.name)
         .collect()
   }

   fn species_field_place(&self, name: &str) -> Outcome<usize> {
      Self::place_of(&self.species_field_names(), name, "species field", "fields")
   }

   /// The species that give a field their own value.
   pub fn species_field_users(&self, name: &str) -> Vec<String> {
      let species = self.list(Kind::Species.key());
      let gives = |entry: &&Json| {
         entry
            .get(SPECIES_VALUES_KEY)
            .is_some_and(|values| values.has(name))
      };
      let users = species.iter().filter(gives);
      users
         .map(|entry| format!("species {}", shown_name(entry)))
         .collect()
   }

   /// The places of the structure one of the walks finds a name at.
   fn found_by(&self, name: &str, walks: &[fn(&mut Json, &mut Renaming<'_>)]) -> Vec<String> {
      let mut structure = self.structure().data().clone();
      let mut renaming = Renaming {
         old: name,
         new: None,
         found: Vec::new(),
      };
      walks.iter().for_each(|walk| walk(&mut structure, &mut renaming));
      renaming.found
   }

   /// What reads a field: derived roles, effect logic, combinations.
   pub fn species_field_readers(&self, name: &str) -> Outcome<Vec<String>> {
      let mut readers = self.found_by(name, &[follow_generation]);
      readers.extend(per_owner(&self.logic_references(
         &[SPECIES_FIELDS_KEY],
         name,
         None,
         "",
      )?));
      readers.extend(self.found_by(name, &[follow_combinations]));
      Ok(readers)
   }

   /// The fields with what uses them.
   pub fn species_field_rows(&self) -> Outcome<Vec<SpeciesFieldRow>> {
      let row = |field: SpeciesField| {
         Ok(SpeciesFieldRow {
            species: self.species_field_users(&field.name).len(),
            readers: self.species_field_readers(&field.name)?,
            field,
         })
      };
      self.species_fields().into_iter().map(row).collect()
   }

   /// A species' values of every field.
   pub fn species_field_values(&self, species: &str) -> Outcome<Vec<SpeciesFieldValue>> {
      let entry = self.entry(Kind::Species, species)?;
      let given = entry.get(SPECIES_VALUES_KEY);
      let value_of = |field: SpeciesField| {
         let own = given.and_then(|given| given.get(&field.name));
         SpeciesFieldValue {
            value: own.unwrap_or(&field.default).clone(),
            is_own: own.is_some(),
            field,
         }
      };
      Ok(self.species_fields().into_iter().map(value_of).collect())
   }

   /// Compiles the fields on their own.
   pub fn check_species_fields(&self) -> Outcome<()> {
      compile_species_fields(self.merged().get(SPECIES_FIELDS_KEY), PLACE)?;
      Ok(())
   }

   fn change_fields<T>(&self, change: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
      self.guarded_section(|| self.check_species_fields(), change)
   }

   /// Changes the entry of a field. Tells whether it is another one afterwards.
   fn change_field_entry(&self, index: usize, change: impl FnOnce(&mut Json)) -> Outcome<bool> {
      let before = self.list(SPECIES_FIELDS_KEY).get(index).cloned();
      self.change_fields(|| {
         self.amend(SPECIES_FIELDS_KEY, |data| {
            change(&mut data.list_or_new(SPECIES_FIELDS_KEY)[index])
         });
         Ok(())
      })?;
      Ok(self.list(SPECIES_FIELDS_KEY).get(index) != before.as_ref())
   }

   fn checked_field_name(&self, name: &str, current: Option<&str>) -> Outcome<String> {
      let own = name.trim();

      if !is_lower_name(own) {
         refuse!(
            "a species field's name is a lower-case identifier (got {})",
            repr_text(own)
         );
      }

      if Some(own) != current && self.species_field_names().iter().any(|known| known == own) {
         refuse!("there is already a species field {}", repr_text(own));
      }

      Ok(own.to_string())
   }

   /// Adds a field, at a place or at the end. Gives the place.
   pub fn add_species_field(
      &self,
      name: &str,
      width: i64,
      default: Option<Json>,
      index: Option<i64>,
   ) -> Outcome<usize> {
      let name = self.checked_field_name(name, None)?;
      check_width(&width.into())?;
      let count = self.species_field_names().len();

      if count >= MAX_SPECIES_FIELDS {
         refuse!("at most {MAX_SPECIES_FIELDS} species fields (the engine's limit)");
      }

      let mut field = Json::object([("name", name.as_str().into()), (WIDTH_KEY, width.into())]);

      if let Some(default) = default {
         check_value(&default, &width.into(), &format!("{name} default"))?;
         field.set(DEFAULT_KEY, default);
      }

      let at = place_in(count, index);
      self.change_fields(|| {
         self.amend(SPECIES_FIELDS_KEY, |data| {
            data.list_or_new(SPECIES_FIELDS_KEY).insert(at, field)
         });
         Ok(at)
      })
   }

   /// Removes a field nothing reads, and the species' values of it. Gives the species that had one.
   pub fn remove_species_field(&self, name: &str) -> Outcome<Vec<String>> {
      let index = self.species_field_place(name)?;
      let shown = repr_text(name);
      let derived = self.found_by(name, &[follow_generation]);

      if !derived.is_empty() {
         refuse!(
            "species field {shown} is read by the derived expression of {}",
            derived.join(", ")
         );
      }

      let owners = per_owner(&self.logic_references(&[SPECIES_FIELDS_KEY], name, None, "")?);

      if !owners.is_empty() {
         refuse!(
            "species field {shown} is read by effect logic: {}",
            owners.join(", ")
         );
      }

      for (walk, reader) in [
         (
            follow_expressions as fn(&mut Json, &mut Renaming<'_>),
            "read by the field rules: ",
         ),
         (follow_combinations, "read by the combination methods: "),
         (follow_eggs, "named by "),
      ] {
         let found = self.found_by(name, &[walk]);

         if !found.is_empty() {
            refuse!("species field {shown} is {reader}{}", found.join(", "));
         }
      }

      let users = self.species_field_users(name);
      self.change_fields(|| {
         self.amend(Kind::Species.key(), |data| {
            for species in records_of(data, Kind::Species.key()) {
               let values = species.get_mut(SPECIES_VALUES_KEY);
               let is_empty = values.is_some_and(|values| {
                  let had = values.remove(name).is_some();
                  had && values.as_object().is_some_and(|values| values.is_empty())
               });

               if is_empty {
                  species.remove(SPECIES_VALUES_KEY);
               }
            }
         });
         self.amend(SPECIES_FIELDS_KEY, |data| {
            data.list_or_new(SPECIES_FIELDS_KEY).remove(index)
         });
         Ok(())
      })?;
      Ok(users)
   }

   /// Renames a field; everything that names it follows. Gives how many places did.
   pub fn rename_species_field(&self, old: &str, new: &str) -> Outcome<usize> {
      let index = self.species_field_place(old)?;
      let new = self.checked_field_name(new, Some(old))?;

      if new == old {
         return Ok(0);
      }

      self.change_fields(|| {
         let species = self.amend(Kind::Species.key(), |data| {
            let species = records_of(data, Kind::Species.key());
            species
               .filter_map(|species| rename_value_key(species.get_mut(SPECIES_VALUES_KEY)?, old, &new))
               .count()
         });
         self.amend(SPECIES_FIELDS_KEY, |data| {
            data.list_or_new(SPECIES_FIELDS_KEY)[index].set("name", new.as_str())
         });
         let logic = self.logic_references(&[SPECIES_FIELDS_KEY], old, Some(&new), RENAME_LABEL)?;
         let mut renaming = Renaming {
            old,
            new: Some(&new),
            found: Vec::new(),
         };
         self.structure().amend(|structure| {
            follow_expressions(structure, &mut renaming);
            follow_combinations(structure, &mut renaming);
            follow_eggs(structure, &mut renaming);
            follow_generation(structure, &mut renaming);
            follow_recruit_rate(structure, &mut renaming);
            follow_yields(structure, &mut renaming);
         });
         Ok(species + logic.len() + renaming.found.len())
      })
   }

   /// Moves a field up or down. Tells whether there was room.
   pub fn move_species_field(&self, name: &str, distance: isize) -> Outcome<bool> {
      let from = self.species_field_place(name)?;
      let Some(to) = moved_place(from, distance, self.species_field_names().len()) else {
         return Ok(false);
      };
      self.change_fields(|| {
         self.amend(SPECIES_FIELDS_KEY, |data| {
            let fields = data.list_or_new(SPECIES_FIELDS_KEY);
            let field = fields.remove(from);
            fields.insert(to, field);
         });
         Ok(true)
      })
   }

   /// Sets one of [`FIELD_PROPERTIES`]; null puts the default back to 0. Tells whether that changed anything.
   pub fn set_species_field(&self, name: &str, property: &str, value: Json) -> Outcome<bool> {
      if !FIELD_PROPERTIES.contains(&property) {
         refuse!(
            "unknown species field property {} (properties: {}; the name: rename)",
            repr_text(property),
            FIELD_PROPERTIES.join(", ")
         );
      }

      let index = self.species_field_place(name)?;
      let field = self
         .list(SPECIES_FIELDS_KEY)
         .get(index)
         .cloned()
         .unwrap_or_default();
      let what = format!("{name} default");

      if property == WIDTH_KEY {
         if value.is_null() {
            refuse!("a species field needs a width (1-{MAX_SPECIES_FIELD_BITS} bits)");
         }

         check_width(&value)?;
         let default = field.get(DEFAULT_KEY).cloned().unwrap_or(UNSTATED_DEFAULT.into());
         check_value(&default, &value, &what)?;

         for species in self.list(Kind::Species.key()).iter() {
            if let Some(own) = species
               .get(SPECIES_VALUES_KEY)
               .and_then(|values| values.get(name))
            {
               check_value(own, &value, &format!("species {} {name}", shown_name(species)))?;
            }
         }
      } else if let Some(word) = value.as_text() {
         let values: Vec<String> = field.entries(VALUES_KEY).iter().map(plain).collect();

         if !values.iter().any(|own| own == word) {
            refuse!(
               "{} is not a value of {} ({})",
               repr_text(word),
               repr_text(name),
               listed_values(&values)
            );
         }
      } else if !value.is_null() {
         check_value(&value, field.get(WIDTH_KEY).unwrap_or(&Json::Null), &what)?;
      }

      let is_usual = value.is_null() || (property == DEFAULT_KEY && value == UNSTATED_DEFAULT.into());
      let value = (!is_usual).then_some(value);
      self.change_field_entry(index, |field| set_or_remove(field, property, value))
   }

   /// Gives a species its value of a field; null, or the field's default, takes it away. Tells whether that changed
   /// anything.
   pub fn set_species_field_value(&self, species: &str, name: &str, value: Json) -> Outcome<bool> {
      let index = self.species_field_place(name)?;
      let field = self.species_fields().swap_remove(index);

      match value.as_text() {
         Some(word) if !field.values.iter().any(|own| own == word) => refuse!(
            "{} is not a value of {} ({})",
            repr_text(word),
            repr_text(name),
            listed_values(&field.values)
         ),
         None if !value.is_null() => {
            check_value(&value, &field.width, &format!("species {species} {name}"))?;
         }
         _ => {}
      }

      let values = |project: &Self| -> Outcome<Option<Json>> {
         Ok(project
            .entry(Kind::Species, species)?
            .get(SPECIES_VALUES_KEY)
            .cloned())
      };
      let before = values(self)?;
      let value = Some(value).filter(|value| !value.is_null() && *value != field.default);
      let mut after = before.clone().filter(|values| values.as_object().is_some());
      let given = after.get_or_insert_with(|| Json::object([]));
      set_or_remove(given, name, value);
      let after = after.filter(|values| values.as_object().is_some_and(|values| !values.is_empty()));
      self.change_fields(|| {
         self.amend_entry(Kind::Species, species, |entry| {
            set_or_remove(entry, SPECIES_VALUES_KEY, after)
         })
      })?;
      Ok(values(self)? != before)
   }

   /// Names the values of a field, from 0; none for a plain number. Tells whether that changed anything.
   pub fn set_species_field_names(&self, name: &str, values: Vec<String>) -> Outcome<bool> {
      let index = self.species_field_place(name)?;
      let values = Some(values).filter(|values| !values.is_empty()).map(Json::array);
      self.change_field_entry(index, |field| set_or_remove(field, VALUES_KEY, values))
   }

   /// Renames a value of a field; species and combinations follow. Gives how many places did.
   pub fn rename_species_field_value(&self, name: &str, old: &str, new: &str) -> Outcome<usize> {
      let index = self.species_field_place(name)?;
      let values = self.species_fields().swap_remove(index).values;
      let new = new.trim();

      if !values.iter().any(|own| own == old) {
         refuse!(
            "{} is not a value of {} ({})",
            repr_text(old),
            repr_text(name),
            listed_values(&values)
         );
      }

      if new.is_empty() || (new != old && values.iter().any(|own| own == new)) {
         refuse!("a value name of its own, got {}", repr_text(new));
      }

      let mut renaming = Renaming {
         old,
         new: Some(new),
         found: Vec::new(),
      };
      self.change_fields(|| {
         self.amend(SPECIES_FIELDS_KEY, |data| {
            let field = &mut data.list_or_new(SPECIES_FIELDS_KEY)[index];
            let names = field.list_mut(VALUES_KEY).into_iter().flatten();
            names
               .filter(|own| own.as_text() == Some(old))
               .for_each(|own| *own = new.into());
            renaming.key(field, DEFAULT_KEY, String::new);
         });
         self.amend(Kind::Species.key(), |data| {
            for species in records_of(data, Kind::Species.key()) {
               if let Some(values) = species.get_mut(SPECIES_VALUES_KEY) {
                  renaming.key(values, name, String::new);
               }
            }
         });
         self
            .structure()
            .amend(|structure| follow_value(structure, name, &mut renaming));
         Ok(renaming.found.len())
      })
   }

   /// The fields as text, with how many there can be and what is wrong with them.
   pub fn species_field_lines(&self) -> Outcome<Vec<String>> {
      let rows = self.species_field_rows()?;
      let mut lines: Vec<String> = rows
         .iter()
         .enumerate()
         .map(|(index, row)| row.text(index))
         .collect();
      lines.push(format!(
         "{}/{MAX_SPECIES_FIELDS} species fields (read as {SPECIES_PREFIX}NAME in derived expressions)",
         rows.len()
      ));
      lines.extend(
         self
            .check_species_fields()
            .err()
            .map(|problem| format!("error: {problem}")),
      );
      Ok(lines)
   }
}

/// Renames a key of a species' values where it stands.
fn rename_value_key(values: &mut Json, old: &str, new: &str) -> Option<()> {
   crate::battle::renames::rename_key(Some(values), old, Some(new)).then_some(())
}

impl SpeciesFieldRow {
   /// The field as text, with its place.
   pub fn text(&self, index: usize) -> String {
      let field = &self.field;
      let unstated = if field.is_default_stated {
         ""
      } else {
         " (unstated)"
      };
      let mut text = format!(
         "{index} {}: {} bit(s) (0-{}), default {}{unstated}; {} species give their own",
         field.name,
         json::plain(&field.width),
         field.highest,
         json::plain(&field.default),
         self.species
      );

      if !field.values.is_empty() {
         text.push_str(&format!("; values {}", field.values.join(", ")));
      }

      if !self.readers.is_empty() {
         text.push_str(&format!("; read by {}", self.readers.join(", ")));
      }

      text
   }
}
