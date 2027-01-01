/// @file
/// See encounter_edits.h.
#include "world_edits/encounter_edits.h"

#include <algorithm>
#include <functional>

#include "compilers/encounter_compiler.h"
#include "compilers/movement_rules.h"
#include "compilers/species.h"
#include "documents/document.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/world.h"

namespace jasper::encounter_edits
{

namespace
{

/// @name Keys
///@{
constexpr const char* kMethods = "encounter_methods";
constexpr const char* kConditions = "encounter_conditions";
constexpr const char* kSharedTables = "encounter_tables";
constexpr const char* kBattle = "battle";
constexpr const char* kEditor = "editor";
constexpr const char* kLabel = "label";
constexpr const char* kName = "name";
constexpr const char* kTrigger = "trigger";
constexpr const char* kVehicles = "vehicles";
constexpr const char* kSlot = "slot";
constexpr const char* kMethod = "method";
constexpr const char* kRate = "rate";
constexpr const char* kSpecies = "species";
constexpr const char* kLevels = "levels";
constexpr const char* kWeight = "weight";
constexpr const char* kRequires = "requires";
constexpr const char* kExcludes = "excludes";
constexpr const char* kModifiers = "modifiers";
constexpr const char* kWhen = "when";
constexpr const char* kMultiply = "multiply";
///@}

constexpr const char* kFolder = "encounters";
constexpr const char* kSharedFile = "encounters/shared.json";
constexpr int64_t kMaxLevel = 255;

/// The highest level told while the world names no battle data.
constexpr int kLevelMax = 100;

/// The lowest and the highest of some levels.
constexpr size_t kEnds = 2;

/// Runs a check of the compiler; its refusal is the editor's.
void check(const std::function<void()>& work)
{
   try
   {
      work();
   }
   catch (const ManifestError& e)
   {
      throw DocumentError(e.what());
   }
}

void check_name(const std::string& name, const std::vector<std::string>& taken, const char* needs, const char* what)
{
   if (trimmed(name).empty())
   {
      throw DocumentError(needs);
   }

   if (contains(taken, name))
   {
      throw DocumentError(message("there is a ", what, " ", json::repr(name), " already"));
   }
}

/// The place of an entry with a name in a list, or nothing.
std::optional<size_t> place_of(const json::Array& list, const std::string& name)
{
   for (size_t i = 0; i < list.size(); i++)
   {
      if (list[i].object() != nullptr && list[i].object()->get(kName).is(name))
      {
         return i;
      }
   }

   return std::nullopt;
}

/// The world's methods as a list to change, the one it has without saying so included.
json::Array listed_methods(const json::Object& world)
{
   const json::Array* given = world.array(kMethods);
   return given != nullptr ? *given
                           : json::Array{json::Object{{kName, encounter_compiler::kStep},
                                                      {kTrigger, encounter_compiler::kStep}}};
}

void set_trigger(const json::Object& world, json::Object& method, const std::string& trigger,
                 const std::optional<std::vector<std::string>>& vehicles)
{
   if (std::ranges::find(encounter_compiler::kTriggers, trigger) == encounter_compiler::kTriggers.end())
   {
      std::vector<std::string> names(encounter_compiler::kTriggers.begin(), encounter_compiler::kTriggers.end());
      throw DocumentError("a method's trigger is " + join(names, " or "));
   }

   method.set(kTrigger, trigger);
   method.remove(kVehicles);

   if (!vehicles)
   {
      return;
   }

   if (trigger != encounter_compiler::kStep)
   {
      throw DocumentError("vehicles apply to step methods only");
   }

   std::vector<std::string> known = VehicleClass::names(world);

   for (const std::string& vehicle : *vehicles)
   {
      if (!contains(known, vehicle))
      {
         throw DocumentError(message("no vehicle class ", json::repr(vehicle), " (the world's: ", join(known, ", "),
                                     ")"));
      }
   }

   method.set(kVehicles, json::Array::of(*vehicles));
}

} // namespace

std::string what(Named kind)
{
   switch (kind)
   {
   case Named::Method:
      return "method";

   case Named::Condition:
      return "condition";

   case Named::Shared:
      break;
   }

   return "shared table";
}

// -- the world's settings ---------------------------------------------------------------------------------------------

std::vector<json::Object> methods(const json::Object& world)
{
   json::Array list = listed_methods(world);
   std::vector<json::Object> found;

   for (const json::Object* method : list.objects())
   {
      found.push_back(*method);
   }

   return found;
}

std::vector<std::string> method_names(const json::Object& world)
{
   std::vector<std::string> names;

   for (const json::Object& method : methods(world))
   {
      names.push_back(json::words(method.get(kName)));
   }

   return names;
}

std::string trigger(const json::Object& method)
{
   return json::words(method.get(kTrigger, encounter_compiler::kStep));
}

void add_method(json::Object& world, const std::string& name, const std::string& trigger)
{
   json::Array list = listed_methods(world);
   check_name(name, method_names(world), "a method needs a name", "method");

   if (list.size() >= static_cast<size_t>(encounter_compiler::kMaxMethods))
   {
      throw DocumentError(message("a world has up to ", encounter_compiler::kMaxMethods, " methods"));
   }

   json::Object method = {{kName, name}};
   set_trigger(world, method, trigger, std::nullopt);
   list.add(std::move(method));
   world.set(kMethods, std::move(list));
}

void set_method(json::Object& world, const std::string& name, const std::string& trigger,
                const std::optional<std::vector<std::string>>& vehicles)
{
   json::Array list = listed_methods(world);
   std::optional<size_t> place = place_of(list, name);

   if (!place)
   {
      throw DocumentError("no method " + json::repr(name));
   }

   set_trigger(world, *list.edit(*place).edit_object(), trigger, vehicles);
   world.set(kMethods, std::move(list));
}

std::vector<std::string> conditions(const json::Object& world)
{
   return world.texts(kConditions);
}

void add_condition(json::Object& world, const std::string& name)
{
   check_name(name, conditions(world), "a condition needs a name", "condition");
   json::Array& list = world.array_or_new(kConditions);

   if (list.size() >= static_cast<size_t>(encounter_compiler::kMaxConditions))
   {
      throw DocumentError(message("a world has up to ", encounter_compiler::kMaxConditions,
                                  " conditions (one bit each)"));
   }

   list.add(name);
}

std::optional<std::string> battle_file(const json::Object& world)
{
   const std::string* file = world.text(kBattle);
   return file != nullptr ? std::optional(*file) : std::nullopt;
}

void set_battle(json::Object& world, const std::string& relative)
{
   world.set(kBattle, relative);
}

KnownSpecies species(const World& world)
{
   std::optional<std::string> battle = battle_file(world.file().data());

   if (!battle)
   {
      return {{}, kLevelMax};
   }

   Species found(world.resolve(*battle), ManifestSources{});
   return {found.names(), found.level_max()};
}

// -- files ------------------------------------------------------------------------------------------------------------

Document* file(World& world, const std::string& map)
{
   const Document& source = world.map(map);
   const std::string* relative = source.data().text(kEncounters);
   return relative != nullptr ? &world.encounter_file(full_path(source.path().parent_path() / *relative)) : nullptr;
}

Document& file_or_new(World& world, const std::string& map)
{
   if (Document* found = file(world, map))
   {
      return *found;
   }

   Document& source = world.map(map);
   std::filesystem::path path = world.resolve(message(kFolder, "/", map, ".json"));

   for (int number = 1; !world.is_free_for_encounters(path); number++)
   {
      path = world.resolve(message(kFolder, "/", map, "_", number, ".json"));
   }

   source.edit("Add encounters", [&]
   {
      source.edit_data().set(kEncounters, relative_path(path, source.path().parent_path()));
   });
   return world.encounter_file(path);
}

Document* shared_file(World& world)
{
   const std::string* relative = world.file().data().text(kSharedTables);
   return relative != nullptr ? &world.encounter_file(world.resolve(*relative)) : nullptr;
}

Document& shared_file_or_new(World& world)
{
   Document& manifest = world.file();

   if (manifest.data().text(kSharedTables) == nullptr)
   {
      manifest.edit("Add shared encounter tables", [&] { manifest.edit_data().set(kSharedTables, kSharedFile); });
   }

   return *shared_file(world);
}

std::vector<Owned> files(World& world)
{
   std::vector<Owned> found;

   for (const std::string& map : world.map_names())
   {
      if (Document* own = file(world, map))
      {
         found.push_back({map, own});
      }
   }

   if (Document* shared = shared_file(world))
   {
      found.push_back({std::nullopt, shared});
   }

   return found;
}

std::vector<const json::Object*> tables(const Document* file)
{
   return file != nullptr ? file->data().objects(kTables) : std::vector<const json::Object*>();
}

std::vector<std::string> shared_names(World& world)
{
   std::vector<std::string> names;

   for (const json::Object* table : tables(shared_file(world)))
   {
      if (const std::string* name = table->text(kName))
      {
         names.push_back(*name);
      }
   }

   return names;
}

// -- tables -----------------------------------------------------------------------------------------------------------

namespace
{

/// A table, for changing it.
json::Object& table_at(json::Object& file, int index)
{
   size_t count = file.objects(kTables).size();

   if (index < 0 || static_cast<size_t>(index) >= count)
   {
      throw DocumentError(message("no table ", index));
   }

   // Its place among the tables, which are the list's objects.
   json::Array& list = *file.edit_array(kTables);
   size_t place = 0;

   for (int seen = -1; seen < index; place++)
   {
      seen += list[place].object() != nullptr ? 1 : 0;
   }

   return *list.edit(place - 1).edit_object();
}

/// Odds, checked as the engine does.
json::Value checked_rate(const json::Value& rate)
{
   constexpr std::string_view kPlace = "rate: ";

   try
   {
      encounter_compiler::read_rate(rate, "rate");
   }
   catch (const ManifestError& e)
   {
      std::string problem = e.what();
      size_t place = problem.find(kPlace);
      throw DocumentError(place != std::string::npos ? problem.erase(place, kPlace.size()) : problem);
   }

   return rate;
}

/// @param except  the table that may have them already, or null
void check_slot(const json::Object& file, const json::Value& slot, const json::Value& method,
                const json::Object* except)
{
   const int64_t* number = slot.integer();

   if (number == nullptr || *number < 0 || *number >= encounter_compiler::kMaxSlots)
   {
      throw DocumentError(message("slots are 0-", encounter_compiler::kMaxSlots - 1));
   }

   for (const json::Object* table : file.objects(kTables))
   {
      if (table != except && table->get(kSlot) == slot && table->get(kMethod) == method)
      {
         throw DocumentError(message("slot ", *number, " has a ", json::repr(method), " table already"));
      }
   }
}

void set_label(json::Object& table, const std::string& label)
{
   if (!label.empty())
   {
      table.child_or_new(kEditor).set(kLabel, label);
   }
   else if (json::Object* editor = table.edit_child(kEditor))
   {
      editor->remove(kLabel);

      if (editor->empty())
      {
         table.remove(kEditor);
      }
   }
}

/// A shared table, or null; good until the shared file changes.
const json::Object* find_shared(World& world, const std::string& name)
{
   for (const json::Object* table : tables(shared_file(world)))
   {
      if (table->get(kName).is(name))
      {
         return table;
      }
   }

   return nullptr;
}

} // namespace

std::string label(const json::Object& table)
{
   const json::Object* editor = table.child(kEditor);
   return editor != nullptr ? editor->text_or(kLabel, "") : "";
}

int add_table(json::Object& file, int64_t slot, const std::string& method, const json::Value& rate,
              const std::string& label, const std::optional<std::string>& shared)
{
   check_slot(file, slot, method, nullptr);
   json::Object table = {{kSlot, slot}, {kMethod, method}};

   if (!label.empty())
   {
      table.set(kEditor, json::Object{{kLabel, label}});
   }

   if (shared)
   {
      table.set(kTable, *shared);
   }

   if (!shared || !rate.is_null())
   {
      table.set(kRate, checked_rate(rate));
   }

   if (!shared)
   {
      table.set(kEntries, json::Array());
   }

   json::Array& list = file.array_or_new(kTables);
   list.add(std::move(table));
   return static_cast<int>(list.size()) - 1;
}

int add_shared(json::Object& file, const std::string& name, const json::Value& rate)
{
   std::vector<std::string> taken;

   for (const json::Object* table : file.objects(kTables))
   {
      taken.push_back(table->text_or(kName, ""));
   }

   check_name(name, taken, "a shared table needs a name", "shared table");
   json::Object table = {{kName, name}, {kRate, checked_rate(rate)}, {kEntries, json::Array()}};
   json::Array& list = file.array_or_new(kTables);
   list.add(std::move(table));
   return static_cast<int>(list.size()) - 1;
}

void remove_table(json::Object& file, int index)
{
   table_at(file, index);
   file.edit_array(kTables)->remove_at(static_cast<size_t>(index));
}

void set_table(json::Object& file, int index, const TableChange& change)
{
   json::Object& table = table_at(file, index);
   json::Value slot = change.slot ? json::Value(*change.slot) : table.get(kSlot);
   json::Value method = change.method ? json::Value(*change.method) : table.get(kMethod);
   check_slot(file, slot, method, &table);

   if (change.slot)
   {
      table.set(kSlot, slot);
   }

   if (change.method)
   {
      table.set(kMethod, method);
   }

   if (change.rate && change.rate->is_null())
   {
      if (!table.contains(kTable))
      {
         throw DocumentError("a table with its own entries needs a rate");
      }

      table.remove(kRate);
   }
   else if (change.rate)
   {
      table.set(kRate, checked_rate(*change.rate));
   }

   if (change.label)
   {
      set_label(table, *change.label);
   }
}

void set_shared_rate(json::Object& file, int index, const json::Value& rate)
{
   table_at(file, index).set(kRate, checked_rate(rate));
}

void link(json::Object& file, int index, const std::string& name)
{
   json::Object& table = table_at(file, index);
   table.remove(kEntries);
   table.remove(kRate);
   table.set(kTable, name);
}

void unlink(World& world, json::Object& file, int index)
{
   json::Object& table = table_at(file, index);
   const std::string* name = table.text(kTable);
   const json::Object* shared = name != nullptr ? find_shared(world, *name) : nullptr;

   if (shared == nullptr)
   {
      throw DocumentError("no shared table " + json::repr(table.get(kTable)));
   }

   // The tables may be in one file: what is copied must not depend on the table that changes.
   json::Value rate = shared->get(kRate, kNewRate);
   json::Value entries = shared->get(kEntries, json::Array());
   table.remove(kTable);

   if (!table.contains(kRate))
   {
      table.set(kRate, std::move(rate));
   }

   table.set(kEntries, std::move(entries));
}

Rolled resolved(World& world, const json::Object& table)
{
   const json::Object* source = &table;
   json::Value rate = table.get(kRate);

   if (table.contains(kTable))
   {
      const std::string* name = table.text(kTable);
      source = nullptr;

      try
      {
         source = name != nullptr ? find_shared(world, *name) : nullptr;
      }
      catch (const StudioError&)
      {
         // A shared file that can't be read gives nothing; the problems below the tables say so.
      }

      rate = table.get(kRate, source != nullptr ? source->get(kRate) : json::Value());
   }

   Rolled rolled = {std::move(rate), {}};

   for (const json::Object* entry : source != nullptr ? source->objects(kEntries) : std::vector<const json::Object*>())
   {
      rolled.entries.push_back(*entry);
   }

   return rolled;
}

// -- entries ----------------------------------------------------------------------------------------------------------

namespace
{

/// A table's own entries, for changing them.
json::Array& entries_at(json::Object& file, int index)
{
   json::Object& table = table_at(file, index);

   if (table.contains(kTable))
   {
      throw DocumentError(message("this table uses the shared table ", json::repr(table.get(kTable)),
                                  ": edit that one, or copy it here first"));
   }

   return table.array_or_new(kEntries);
}

json::Object& entry_at(json::Array& list, int number)
{
   bool is_there = number >= 0 && static_cast<size_t>(number) < list.size();
   json::Object* entry = is_there ? list.edit(static_cast<size_t>(number)).edit_object() : nullptr;

   if (entry == nullptr)
   {
      throw DocumentError(message("no entry ", number));
   }

   return *entry;
}

/// Levels as they are stored: one, or the lowest and the highest.
json::Value checked_levels(const json::Value& levels)
{
   const json::Array* pair = levels.array();

   if (levels.integer() == nullptr && (pair == nullptr || pair->size() != kEnds))
   {
      throw DocumentError("levels are a level or [lowest, highest]");
   }

   const int64_t* lowest = pair != nullptr ? (*pair)[0].integer() : levels.integer();
   const int64_t* highest = pair != nullptr ? (*pair)[1].integer() : levels.integer();

   if (lowest == nullptr || highest == nullptr || *lowest < 1 || *lowest > *highest || *highest > kMaxLevel)
   {
      throw DocumentError(message("levels are 1-", kMaxLevel, ", lowest first"));
   }

   return *lowest == *highest ? json::Value(*lowest) : levels;
}

void check_modifiers(const json::Array& modifiers)
{
   constexpr size_t kFields = 2;

   if (modifiers.size() > static_cast<size_t>(encounter_compiler::kMaxModifiers))
   {
      throw DocumentError(message("an entry has up to ", encounter_compiler::kMaxModifiers, " modifiers"));
   }

   for (const json::Value& modifier : modifiers)
   {
      const json::Object* given = modifier.object();

      if (given == nullptr || given->size() != kFields || !given->contains(kWhen) || !given->contains(kMultiply))
      {
         throw DocumentError("a modifier is {\"when\": condition, \"multiply\": number}");
      }

      std::string place = "multiplier for " + json::words(given->get(kWhen));
      check([&] { encounter_compiler::read_multiplier(given->get(kMultiply), place); });
   }
}

/// Refuses an entry that both needs a condition and is kept out by it.
void check_conditions(const json::Object& entry, const json::Object& fields)
{
   auto wanted = [&](const char* key) { return (fields.contains(key) ? fields : entry).texts(key); };
   std::vector<std::string> excluded = wanted(kExcludes);

   if (std::ranges::any_of(wanted(kRequires), [&](const std::string& name) { return contains(excluded, name); }))
   {
      throw DocumentError("a condition cannot be both required and excluded");
   }
}

} // namespace

int add_entry(json::Object& file, int index, const std::string& species, const json::Value& levels,
              const json::Value& weight, const json::Object& fields)
{
   json::Array& list = entries_at(file, index);

   if (list.size() >= static_cast<size_t>(encounter_compiler::kMaxEntries))
   {
      throw DocumentError(message("a table has up to ", encounter_compiler::kMaxEntries, " entries"));
   }

   int number = static_cast<int>(list.size());
   list.add(json::Object{{kSpecies, species}, {kLevels, checked_levels(levels)}, {kWeight, 1}});
   json::Object given = fields;
   given.set(kWeight, weight);
   set_entry(file, index, number, given);
   return number;
}

void set_entry(json::Object& file, int index, int number, const json::Object& fields)
{
   json::Object& entry = entry_at(entries_at(file, index), number);

   if (fields.contains(kSpecies) && trimmed(fields.text_or(kSpecies, "")).empty())
   {
      throw DocumentError("an entry needs a species");
   }

   json::Object single;

   if (fields.contains(kLevels))
   {
      single.set(kLevels, checked_levels(fields.get(kLevels)));
   }

   if (int64_t weight = fields.integer(kWeight, 0);
       fields.contains(kWeight) && (weight < 1 || weight > encounter_compiler::kMaxWeight))
   {
      throw DocumentError(message("weights are 1-", encounter_compiler::kMaxWeight));
   }

   if (const json::Array* modifiers = fields.array(kModifiers))
   {
      check_modifiers(*modifiers);
   }

   check_conditions(entry, fields);

   for (const char* key : {kSpecies, kLevels, kWeight})
   {
      if (fields.contains(key))
      {
         entry.set(key, single.get(key, fields.get(key)));
      }
   }

   for (const char* key : {kRequires, kExcludes, kModifiers})
   {
      const json::Array* list = fields.array(key);

      if (list != nullptr && !list->empty())
      {
         entry.set(key, *list);
      }
      else if (fields.contains(key))
      {
         entry.remove(key);
      }
   }
}

void remove_entry(json::Object& file, int index, int number)
{
   json::Array& list = entries_at(file, index);
   entry_at(list, number);
   list.remove_at(static_cast<size_t>(number));
}

int move_entry(json::Object& file, int index, int number, int delta)
{
   std::vector<json::Value>& list = entries_at(file, index).edit_all();
   int count = static_cast<int>(list.size());
   int place = number + delta;

   if (number < 0 || number >= count || place < 0 || place >= count)
   {
      return number;
   }

   std::swap(list[static_cast<size_t>(number)], list[static_cast<size_t>(place)]);
   return place;
}

// -- names ------------------------------------------------------------------------------------------------------------

namespace
{

/// The kind in the messages that say "shared" for a shared table.
std::string short_name(Named kind)
{
   return kind == Named::Shared ? "shared" : what(kind);
}

std::vector<std::string> names_of(World& world, Named kind)
{
   switch (kind)
   {
   case Named::Method:
      return method_names(world.file().data());

   case Named::Condition:
      return conditions(world.file().data());

   case Named::Shared:
      break;
   }

   return shared_names(world);
}

/// Whether an entry uses a condition.
bool names_condition(const json::Object& entry, const std::string& name)
{
   return contains(entry.texts(kRequires), name) || contains(entry.texts(kExcludes), name) ||
          std::ranges::any_of(entry.objects(kModifiers), [&](const json::Object* modifier)
   {
      return modifier->get(kWhen).is(name);
   });
}

/// Whether a table uses a name.
bool does_use(const json::Object& table, Named kind, const std::string& name)
{
   switch (kind)
   {
   case Named::Method:
      return table.get(kMethod).is(name);

   case Named::Shared:
      return table.get(kTable).is(name);

   case Named::Condition:
      break;
   }

   return std::ranges::any_of(table.objects(kEntries), [&](const json::Object* entry)
   {
      return names_condition(*entry, name);
   });
}

bool does_file_use(const Document& file, Named kind, const std::string& name)
{
   return std::ranges::any_of(tables(&file), [&](const json::Object* table) { return does_use(*table, kind, name); });
}

/// Replaces a text in the list a key holds.
void replace_text(json::Object& object, const char* key, const std::string& old_name, const std::string& new_name)
{
   if (json::Array* list = object.edit_array(key))
   {
      for (json::Value& value : list->edit_all())
      {
         value = value.is(old_name) ? json::Value(new_name) : value;
      }
   }
}

void rename_condition(json::Object& entry, const std::string& old_name, const std::string& new_name)
{
   replace_text(entry, kRequires, old_name, new_name);
   replace_text(entry, kExcludes, old_name, new_name);
   json::Array* modifiers = entry.edit_array(kModifiers);

   for (size_t i = 0; modifiers != nullptr && i < modifiers->size(); i++)
   {
      json::Object* modifier = modifiers->edit(i).edit_object();

      if (modifier != nullptr && modifier->get(kWhen).is(old_name))
      {
         modifier->set(kWhen, new_name);
      }
   }
}

void rename_in(json::Object& table, Named kind, const std::string& old_name, const std::string& new_name)
{
   if (kind != Named::Condition)
   {
      table.set(kind == Named::Method ? kMethod : kTable, new_name);
      return;
   }

   json::Array* entries = table.edit_array(kEntries);

   for (size_t i = 0; entries != nullptr && i < entries->size(); i++)
   {
      if (json::Object* entry = entries->edit(i).edit_object())
      {
         rename_condition(*entry, old_name, new_name);
      }
   }
}

/// Renames one where it is listed: in the world, or in the shared file.
void rename_listed(json::Object& owner, Named kind, const std::string& old_name, const std::string& new_name)
{
   if (kind == Named::Condition)
   {
      replace_text(owner, kConditions, old_name, new_name);
      return;
   }

   const char* key = kind == Named::Method ? kMethods : kTables;
   json::Array list = kind == Named::Method ? listed_methods(owner) : *owner.array(kTables);

   if (std::optional<size_t> place = place_of(list, old_name))
   {
      list.edit(*place).edit_object()->set(kName, new_name);
   }

   owner.set(key, std::move(list));
}

/// The document that lists the names of a kind.
Document& owner_of(World& world, Named kind)
{
   Document* shared = kind == Named::Shared ? shared_file(world) : nullptr;
   return shared != nullptr ? *shared : world.file();
}

} // namespace

void rename(World& world, Named kind, const std::string& old_name, const std::string& new_name)
{
   if (trimmed(new_name).empty())
   {
      throw DocumentError("names cannot be empty");
   }

   if (old_name == new_name)
   {
      return;
   }

   std::vector<std::string> names = names_of(world, kind);

   if (!contains(names, old_name))
   {
      throw DocumentError(message("no ", short_name(kind), " ", json::repr(old_name)));
   }

   if (contains(names, new_name))
   {
      throw DocumentError(message("there is a ", short_name(kind), " ", json::repr(new_name), " already"));
   }

   std::string label = "Rename " + what(kind);

   EditGroup::run([&]
   {
      Document& owner = owner_of(world, kind);
      owner.edit(label, [&] { rename_listed(owner.edit_data(), kind, old_name, new_name); });

      for (const Owned& user : files(world))
      {
         if (!does_file_use(*user.file, kind, old_name))
         {
            continue;
         }

         user.file->edit(label, [&]
         {
            json::Object& data = user.file->edit_data();
            int count = static_cast<int>(data.objects(kTables).size());

            for (int i = 0; i < count; i++)
            {
               if (json::Object& table = table_at(data, i); does_use(table, kind, old_name))
               {
                  rename_in(table, kind, old_name, new_name);
               }
            }
         });
      }
   });
}

void remove(World& world, Named kind, const std::string& name)
{
   std::vector<std::string> users;

   for (const Owned& owned : files(world))
   {
      if (does_file_use(*owned.file, kind, name))
      {
         users.push_back(owned.map ? "map " + *owned.map : "shared tables");
      }
   }

   if (!users.empty())
   {
      throw DocumentError(message("the ", short_name(kind), " ", json::repr(name), " is used by ", join(users, ", ")));
   }

   std::vector<std::string> names = names_of(world, kind);

   if (!contains(names, name))
   {
      throw DocumentError(message("no ", what(kind), " ", json::repr(name)));
   }

   if (kind == Named::Method && names.size() == 1)
   {
      throw DocumentError("a world keeps at least one method");
   }

   Document& owner = owner_of(world, kind);
   const char* key = kind == Named::Method ? kMethods : kind == Named::Condition ? kConditions : kTables;

   owner.edit("Remove " + what(kind), [&]
   {
      std::erase_if(owner.edit_data().array_or_new(key).edit_all(), [&](const json::Value& value)
      {
         return kind == Named::Condition ? value.is(name)
                                         : value.object() != nullptr && value.object()->get(kName).is(name);
      });
   });
}

} // namespace jasper::encounter_edits
