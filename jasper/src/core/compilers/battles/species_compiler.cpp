/// @file
/// See species_compiler.h.
#include "compilers/battles/species_compiler.h"

#include <algorithm>
#include <map>

#include "collections.h"
#include "compilers/rulesets/ruleset_limits.h"

namespace jasper::battles
{

int SpeciesField::max() const
{
   return static_cast<int>((int64_t{1} << width) - 1);
}

namespace species_compiler
{

namespace
{

constexpr const char* kSlotName = "passive";

const Keys kSlotKeys = {"name", "rolled"};
const Keys kFieldKeys = {"name", "width", "default", "values"};
const Keys kSpeciesKeys = {"name", "types", "base", "passives", "growth", "exp_yield", "front", "back", "learnset",
                           "fields", "transforms", "forms", "teachable", "combine_moves", "unowned_items"};

std::vector<std::string> names_of_values(const json::Object& entry, int width, const std::string& place)
{
   std::string where = place + ".values";
   json::Value given = entry.get("values", json::Array());

   if (given.array() == nullptr || !std::ranges::all_of(*given.array(), is_identifier))
   {
      refuse(where, ": a list of lower-case identifiers (value 0 first)");
   }

   std::vector<std::string> values = given.array()->texts();

   if (distinct(values).size() != values.size())
   {
      refuse(where, ": a name is given twice");
   }

   if (static_cast<int64_t>(values.size()) > int64_t{1} << width)
   {
      refuse(where, ": ", values.size(), " names do not fit ", width, " bits");
   }

   return values;
}

SpeciesField one_field(const json::Object& entry, const std::vector<SpeciesField>& others, const std::string& place)
{
   const json::Value& name = entry.get("name");

   if (!is_identifier(name))
   {
      refuse(place, ".name: a lower-case identifier, got ", quote(name));
   }

   if (std::ranges::find(others, *name.text(), &SpeciesField::name) != others.end())
   {
      refuse(place, ".name: ", quote(name), " declared twice");
   }

   int width = integer(entry.get("width"), 1, kMaxFieldBits, place + ".width");
   SpeciesField field = {.name = *name.text(), .width = width, .values = names_of_values(entry, width, place)};
   field.usual = field_value(entry.get("default", 0), field, place + ".default");
   return field;
}

std::vector<int> passives_of(const json::Object& entry, const Scope& scope, const std::string& place)
{
   json::Value given = entry.get("passives", json::Array());

   if (given.array() == nullptr || given.array()->size() > scope.slots.size())
   {
      refuse(place, ".passives: up to ", scope.slots.size(), ", one per passive slot (",
             names_joined(scope.slots, &PassiveSlot::name), "; structure passive_slots)");
   }

   std::vector<int> passives = mapped(*given.array(), [&](const json::Value& name)
   {
      return name.is_null() ? kNone8 : scope.passives.of(name, place + ".passives");
   });
   passives.resize(scope.slots.size(), kNone8);
   return passives;
}

std::vector<LearnedMove> learnset_of(const json::Object& entry, const Scope& scope, int level_max,
                                     const std::string& place)
{
   std::vector<LearnedMove> learnset;

   for (const json::Value& value : list_of(entry, "learnset"))
   {
      std::string where = message(place, ".learnset[", learnset.size(), "]");

      if (value.array() == nullptr || value.array()->size() != kPair)
      {
         refuse(where, ": [level, move]");
      }

      int level = integer((*value.array())[0], 1, level_max, where);
      learnset.push_back({level, scope.moves.of((*value.array())[1], where)});
   }

   std::ranges::stable_sort(learnset, {}, &LearnedMove::level);
   std::map<int, int> at_level;

   for (const LearnedMove& learned : learnset)
   {
      at_level[learned.level]++;
   }

   for (const auto& [level, count] : at_level)
   {
      if (level > 1 && count > kMaxLearnPerLevel)
      {
         refuse(place, ".learnset: at most ", kMaxLearnPerLevel, " moves at one level (", level, ")");
      }
   }

   if (learnset.empty())
   {
      refuse(place, ": needs at least one learnset move");
   }

   if (learnset.size() > kMaxLearnset)
   {
      refuse(place, ": at most ", kMaxLearnset, " learnset entries");
   }

   return learnset;
}

OrderedMap<int> fields_of(const json::Object& entry, const Scope& scope, const std::string& place)
{
   json::Value given = entry.get("fields", json::Object());

   if (given.object() == nullptr)
   {
      refuse(place, ".fields: an object {species field: value}");
   }

   std::vector<std::string> names = mapped(scope.fields, &SpeciesField::name);

   if (std::vector<std::string> unknown = without(given.object()->keys(), names); !unknown.empty())
   {
      refuse(place, ".fields.", unknown.front(), ": not a species field of the structure (",
             listed(names, "none declared"), "; species_fields)");
   }

   OrderedMap<int> values;

   for (const SpeciesField& field : scope.fields)
   {
      values.add(field.name, field_value(given.object()->get(field.name, field.usual), field,
                                         place + ".fields." + field.name));
   }

   return values;
}

std::optional<std::vector<int>> teachable_of(const json::Value& value, const Scope& scope, const std::string& place)
{
   if (value.is_null())
   {
      return std::nullopt;
   }

   std::string where = place + ".teachable";
   std::vector<std::string> names = value.array() != nullptr ? value.array()->texts() : std::vector<std::string>();

   if (value.array() == nullptr || distinct(names).size() != names.size())
   {
      refuse(where, ": a list of move names (each once)");
   }

   std::vector<int> moves =
      mapped(*value.array(), [&](const json::Value& name) { return scope.moves.of(name, where); });
   std::ranges::sort(moves);
   return moves;
}

SpeciesInfo one(const json::Object& entry, const Scope& scope, int level_max, int types_per_species,
                const std::string& place, const BattleTexts& texts)
{
   json::Value types = entry.get("types", json::Array());

   if (types.array() == nullptr || types.array()->empty() || count_of(*types.array()) > types_per_species)
   {
      refuse(place, ".types: 1 to ", types_per_species, " types (chart.types_per_species)");
   }

   SpeciesInfo made;
   made.types = mapped(*types.array(), [&](const json::Value& type) { return scope.types.of(type, place + ".types"); });
   made.types.resize(ruleset_limits::kMaxTypesPer, kNone8);
   const json::Array* base = entry.array("base");

   if (base == nullptr || base->size() != scope.stats.size())
   {
      refuse(place, ".base: ", scope.stats.size(), " base stats (", join(scope.stats, " "), ")");
   }

   made.base_stats =
      mapped(*base, [&](const json::Value& value) { return integer(value, 1, kU16Max, place + ".base"); });
   made.passives = passives_of(entry, scope, place);
   made.growth = position(scope.growth, entry.get("growth"));

   if (made.growth < 0)
   {
      refuse(place, ".growth: one of ", join(scope.growth, ", "));
   }

   made.learnset = learnset_of(entry, scope, level_max, place);
   made.fields = fields_of(entry, scope, place);
   made.teachable = teachable_of(entry.get("teachable"), scope, place);

   if (entry.text("name") == nullptr)
   {
      refuse(place, ": needs a name");
   }

   auto picture = [&](const char* side) -> uint32_t
   {
      return entry.get(side).is_truthy() ? asset_key(entry.get(side), place + "." + side) : 0;
   };

   made.name = *entry.text("name");
   made.key = asset_key(message(kKeySpace, ":", made.name), place);
   made.text = texts.text(made.name, place + ".name");
   made.front = picture("front");
   made.back = picture("back");
   made.exp_yield = integer(entry.get("exp_yield", 0), 0, kU16Max, place + ".exp_yield");
   return made;
}

} // namespace

std::vector<PassiveSlot> compile_slots(const json::Value& value, int most, const std::string& where)
{
   if (value.is_null())
   {
      return {{kSlotName, true}};
   }

   const json::Array* entries = value.array();

   if (entries == nullptr || entries->empty() || count_of(*entries) > most)
   {
      refuse(where, ": passive_slots: a list of 1 to ", most, " passive slots (this platform's engine holds ", most,
             ")");
   }

   std::vector<PassiveSlot> slots;

   for (const json::Value& given : *entries)
   {
      std::string place = message(where, ": passive_slots[", slots.size(), "]");
      const json::Object& entry = check_keys(given, kSlotKeys, place);
      const json::Value& name = entry.get("name");

      if (!is_identifier(name))
      {
         refuse(place, ".name: a lower-case identifier, got ", quote(name));
      }

      if (std::ranges::find(slots, *name.text(), &PassiveSlot::name) != slots.end())
      {
         refuse(place, ": passive slot ", quote(name), " is declared twice");
      }

      slots.push_back({*name.text(), flag(entry, "rolled", true, place)});
   }

   return slots;
}

std::vector<SpeciesField> compile_fields(const json::Value& value, const std::string& where)
{
   if (!value.is_null() && (value.array() == nullptr || value.array()->size() > kMaxFields))
   {
      refuse(where, ": species_fields: a list of at most ", kMaxFields, " fields");
   }

   std::vector<SpeciesField> fields;

   for (const json::Value& entry : value.is_null() ? json::Array() : *value.array())
   {
      std::string place = message(where, ": species_fields[", fields.size(), "]");
      fields.push_back(one_field(check_keys(entry, kFieldKeys, place), fields, place));
   }

   return fields;
}

int field_value(const json::Value& value, const SpeciesField& field, const std::string& where)
{
   if (value.text() == nullptr)
   {
      return integer(value, 0, field.max(), where);
   }

   int index = position(field.values, value);

   if (index < 0)
   {
      refuse(where, ": ", quote(value), " is not a value of ", quote(field.name), " (",
             listed(field.values, "it names no values"), ")");
   }

   return index;
}

std::vector<SpeciesInfo> compile(const json::Array& entries, const Scope& scope, int level_max, int types_per_species,
                                 const std::string& where, const BattleTexts& texts)
{
   std::vector<SpeciesInfo> species;

   for (const json::Value& value : entries)
   {
      std::string place = message(where, ": species[", species.size(), "] (", shown(value_in(value, "name")), ")");
      species.push_back(one(check_keys(value, kSpeciesKeys, place), scope, level_max, types_per_species, place,
                            texts));
   }

   std::ranges::stable_sort(species, {}, &SpeciesInfo::key);
   auto same = std::ranges::adjacent_find(species, {}, &SpeciesInfo::key);

   if (same != species.end())
   {
      refuse(where, ": species ", quote(same->name), " and ", quote(std::next(same)->name), " have the same key");
   }

   return species;
}

int slot_of(const json::Value& value, const std::vector<PassiveSlot>& slots, const std::string& where)
{
   return value.text() == nullptr
             ? integer(value, 0, count_of(slots) - 1, where)
             : choice(value, mapped(slots, &PassiveSlot::name), where, "one of the passive slots");
}

} // namespace species_compiler

} // namespace jasper::battles
