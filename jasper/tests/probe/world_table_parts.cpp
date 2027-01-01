/// @file
/// The parts of the "world edit" call about encounter tables and the worlds tree.
#include <format>
#include <functional>
#include <map>

#include "documents/document.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/encounter_edits.h"
#include "world_edits/encounter_words.h"
#include "world_parts.h"
#include "worlds/world.h"
#include "worlds/world_regions.h"

namespace jasper::probe
{

namespace
{

using Changes = std::map<std::string, std::function<void()>>;

void run_change(const Changes& changes, const json::Object& request)
{
   auto change = changes.find(text_of(request, "do"));

   if (change == changes.end())
   {
      refuse_unknown();
   }

   change->second();
}

/// A text of the request, or nothing.
std::optional<std::string> optional_text(const json::Object& request, const char* key)
{
   const std::string* text = request.text(key);
   return text != nullptr ? std::optional(*text) : std::nullopt;
}

// -- encounters -------------------------------------------------------------------------------------------------------

encounter_edits::Named named_kind(const json::Object& request)
{
   std::string kind = text_of(request, "kind");
   return kind == "condition" ? encounter_edits::Named::Condition
          : kind == "shared"  ? encounter_edits::Named::Shared
                              : encounter_edits::Named::Method;
}

/// The changes that are not of one encounter file.
Changes world_changes(World& world, const json::Object& request)
{
   std::string name = text_of(request, "name");
   std::string next = text_of(request, "new");

   auto edit = [&world](const std::function<void(json::Object&)>& work)
   {
      world.file().edit("change", [&] { work(world.file().edit_data()); });
   };

   return {
      {"add method", [=]
      {
         edit([&](json::Object& data) { encounter_edits::add_method(data, name, next); });
      }},
      {"set method", [=]
      {
         std::optional<std::vector<std::string>> vehicles;

         if (const json::Array* names = request.array("names"))
         {
            vehicles = names->texts();
         }

         edit([&](json::Object& data) { encounter_edits::set_method(data, name, next, vehicles); });
      }},
      {"add condition", [=] { edit([&](json::Object& data) { encounter_edits::add_condition(data, name); }); }},
      {"rename", [=, &world] { encounter_edits::rename(world, named_kind(request), name, next); }},
      {"remove", [=, &world] { encounter_edits::remove(world, named_kind(request), name); }},
   };
}

/// The changes of one encounter file's tables.
Changes table_changes(World& world, json::Object& file, const json::Object& request)
{
   int index = number_of(request, "index");
   int entry = number_of(request, "entry");
   int64_t slot = request.integer("slot", 0);
   std::string name = text_of(request, "name");
   std::string next = text_of(request, "new");
   json::Value value = request.get("value");
   json::Object fields = request.child("fields") != nullptr ? *request.child("fields") : json::Object();

   return {
      {"add table", [=, &file]
      {
         encounter_edits::add_table(file, slot, name, value, text_of(request, "label"), optional_text(request, "new"));
      }},
      {"add shared", [=, &file] { encounter_edits::add_shared(file, name, value); }},
      {"remove table", [=, &file] { encounter_edits::remove_table(file, index); }},
      {"set table", [=, &file]
      {
         encounter_edits::set_table(file, index, {.slot = slot, .method = name,
                                                  .label = optional_text(request, "label")});
      }},
      {"rate", [=, &file] { encounter_edits::set_table(file, index, {.rate = value}); }},
      {"link", [=, &file] { encounter_edits::link(file, index, next); }},
      {"unlink", [=, &file, &world] { encounter_edits::unlink(world, file, index); }},
      {"add entry", [=, &file]
      {
         encounter_edits::add_entry(file, index, name, request.get("levels"), value, fields);
      }},
      {"set entry", [=, &file] { encounter_edits::set_entry(file, index, entry, fields); }},
      {"remove entry", [=, &file] { encounter_edits::remove_entry(file, index, entry); }},
      {"move entry", [=, &file] { encounter_edits::move_entry(file, index, entry, number_of(request, "delta")); }},
   };
}

/// The rows of one encounter file.
void add_file_rows(World& world, const encounter_edits::Owned& owned, Lines& rows)
{
   rows.push_back(owned.map.value_or("None") + " " + json::format_plain(owned.file->data()));

   for (const json::Object* table : encounter_edits::tables(owned.file))
   {
      encounter_edits::Rolled rolled = encounter_edits::resolved(world, *table);
      std::vector<double> shares = encounter_words::shares(rolled.entries, {"night"});
      rows.push_back(encounter_words::describe_rate(rolled.rate) + " " + encounter_edits::label(*table));

      for (size_t i = 0; i < shares.size(); i++)
      {
         rows.push_back(std::format("{:.4f} ", shares[i]) +
                        encounter_words::modifiers_text(rolled.entries[i].get("modifiers")));
      }
   }
}

void add_map_rows(World& world, const std::string& map, Lines& rows)
{
   for (const auto& [slot, cells] : encounter_words::cells(world.map(map).data()))
   {
      Lines places;

      for (Cell cell : cells)
      {
         places.push_back(message("(", cell.x, ", ", cell.y, ")"));
      }

      rows.push_back(message(slot, ": [", join(places, ", "), "]"));
   }

   // Two slots that worlds here use, and one between them.
   for (int slot : {0, 1, 3})
   {
      rows.push_back(encounter_words::describe_slot(world, map, slot));
   }
}

/// What a function gives, or why it refuses.
std::string answer_of(const std::function<std::string()>& read)
{
   try
   {
      return read();
   }
   catch (const StudioError& e)
   {
      return e.what();
   }
}

} // namespace

void change_encounters(World& world, const json::Object& request)
{
   Changes changes = world_changes(world, request);

   if (changes.contains(text_of(request, "do")))
   {
      run_change(changes, request);
      return;
   }

   const std::string* map = request.text("map");
   Document& file = map != nullptr ? encounter_edits::file_or_new(world, *map)
                                   : encounter_edits::shared_file_or_new(world);
   file.edit("change", [&] { run_change(table_changes(world, file.edit_data(), request), request); });
}

State encounters_state(World& world)
{
   State state;

   for (const encounter_edits::Owned& owned : encounter_edits::files(world))
   {
      add_file_rows(world, owned, state.shown);
   }

   for (const std::string& map : world.map_names())
   {
      add_map_rows(world, map, state.shown);
   }

   for (const char* text : {"rain x0, night x2.5", "night*2", "swarm x1/2 , ", "night", "", "a b x50%"})
   {
      state.shown.push_back(message(text, ": ", answer_of([&]
      {
         return encounter_words::modifiers_text(encounter_words::typed_modifiers(text));
      })));
   }

   state.shown.push_back(answer_of([&]
   {
      encounter_edits::KnownSpecies known = encounter_edits::species(world);
      return message(json::repr(json::Array::of(known.names)), " ", known.level_max);
   }));

   if (std::optional<std::string> error = encounter_words::error(world, std::nullopt))
   {
      state.problems.push_back("error: " + *error);
   }

   for (const std::string& map : world.map_names())
   {
      Lines found = encounter_words::problems(world, map);
      state.problems.insert(state.problems.end(), found.begin(), found.end());
   }

   return state;
}

// -- the worlds tree --------------------------------------------------------------------------------------------------

namespace
{

/// The rows of a table of rules.
void add_rules(const std::vector<RuleValue>& rows, bool is_shown_value, Lines& lines)
{
   for (const RuleValue& row : rows)
   {
      std::string value = row.value.is_null() ? "none"
                          : is_shown_value    ? world_regions::shown_value(*row.rule, row.value)
                                              : json::format_flat(row.value);
      lines.push_back(message(row.rule->group, ".", row.rule->key, " = ", value, " (", row.source, ")"));
   }
}

void add_nodes(const json::Object& data, const std::vector<LevelNode>& nodes, Lines& lines)
{
   for (const LevelNode& node : nodes)
   {
      lines.push_back(message(node.kind ? name_of(*node.kind) : "map", " ", node.name));

      if (node.kind)
      {
         add_rules(world_regions::level_rules(data, {*node.kind, node.name}), false, lines);
      }

      add_nodes(data, node.children, lines);
   }
}

} // namespace

void change_regions(World& world, const json::Object& request)
{
   LevelRef level = {level_kind(text_of(request, "kind")).value_or(LevelKind::World), text_of(request, "name")};
   std::string map = text_of(request, "map");
   std::string next = text_of(request, "new");
   std::string key = text_of(request, "key");
   json::Value value = request.get("value");

   if (text_of(request, "do") == "map rule")
   {
      Document& changed = world.map(map);
      changed.edit("change", [&] { world_regions::set_map_rule(changed.edit_data(), key, value); });
      return;
   }

   if (text_of(request, "do") == "new map")
   {
      world.add_map(map, {}, {}, next);
      return;
   }

   world.file().edit("change", [&]
   {
      json::Object& data = world.file().edit_data();

      run_change({
         {"add", [&] { world_regions::add_level(data, level, next); }},
         {"rename", [&] { world_regions::rename_level(data, level, next); }},
         {"remove", [&] { world_regions::remove_level(data, level); }},
         {"move", [&] { world_regions::move_map(data, map, level.name); }},
         {"rule", [&] { world_regions::set_rule(data, level, key, value); }},
         {"label", [&] { world_regions::set_label(data, level, next); }},
         {"repeat", [&] { world_regions::allow_duplicates(data, value == json::Value(true)); }},
         {"build", [&] { world_regions::build_from_groups(data, next); }},
      }, request);
   });
}

State regions_state(World& world)
{
   const json::Object& data = world.file().data();
   State state;
   add_nodes(data, world_regions::tree(data, world.map_names()), state.shown);

   try
   {
      for (const std::string& map : world.map_names())
      {
         add_rules(world.map_rules(map), true, state.shown);
      }
   }
   catch (const StudioError& e)
   {
      state.shown.push_back(e.what());
   }

   return state;
}

} // namespace jasper::probe
