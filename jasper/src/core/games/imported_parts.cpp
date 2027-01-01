/// @file
/// See imported_parts.h.
#include "games/imported_parts.h"

#include <algorithm>
#include <functional>
#include <optional>
#include <set>
#include <sstream>

#include "compilers/encounter_compiler.h"
#include "compilers/movement_rules.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/encounter_edits.h"
#include "world_edits/location_edits.h"
#include "worlds/world.h"

namespace jasper::imported_parts
{

namespace
{

/// The number a name that is taken gets first.
constexpr int kFirstNumber = 2;

/// The folder of new encounter files, beside the world file.
constexpr const char* kEncounterFolder = "encounters";
constexpr const char* kMapFolder = "maps";
constexpr const char* kStepTrigger = "step";

constexpr const char* kEvents = "events";
constexpr const char* kWarps = "warps";
constexpr const char* kObjects = "objects";
constexpr const char* kPages = "pages";
constexpr const char* kOverrides = "overrides";
constexpr const char* kSets = "override_sets";
constexpr const char* kLocation = "location";
constexpr const char* kConditions = "encounter_conditions";

constexpr size_t kMaxLocations = 255;

/// The condition names an entry of a table uses, in order.
std::vector<std::string> conditions_of(const json::Object& entry)
{
   std::vector<std::string> names = entry.texts("requires");
   std::vector<std::string> excluded = entry.texts("excludes");
   names.insert(names.end(), excluded.begin(), excluded.end());

   for (const json::Object* modifier : entry.objects("modifiers"))
   {
      names.push_back(modifier->text_or("when", ""));
   }

   return names;
}

/// The names of a list that another one lacks.
std::vector<std::string> lacking(const std::vector<std::string>& names, const std::vector<std::string>& others)
{
   std::vector<std::string> left = names;
   std::erase_if(left, [&](const std::string& name) { return contains(others, name); });
   return left;
}

/// A map's encounter tables, with the entries of shared ones in them.
json::Array own_tables(World& source, const Document& file)
{
   json::Array tables;

   for (const json::Object* listed : encounter_edits::tables(&file))
   {
      json::Object table = *listed;

      if (table.contains(encounter_edits::kTable))
      {
         encounter_edits::Rolled rolled = encounter_edits::resolved(source, table);
         json::Array entries;
         std::ranges::for_each(rolled.entries, [&](const json::Object& entry) { entries.add(entry); });
         table.remove(encounter_edits::kTable);
         table.set("rate", rolled.rate.is_null() ? json::Value(encounter_edits::kNewRate) : rolled.rate);
         table.set(encounter_edits::kEntries, std::move(entries));
      }

      tables.add(std::move(table));
   }

   return tables;
}

/// Adds the methods and conditions imported tables use, and the battle data's place.
void add_encounter_names(json::Object& world, const std::vector<json::Object>& source_methods,
                         const std::vector<std::string>& methods, const std::vector<std::string>& conditions,
                         const std::optional<std::string>& battle)
{
   std::vector<std::string> modes = VehicleClass::names(world);

   for (const std::string& name : methods)
   {
      auto from = std::ranges::find_if(source_methods,
                                       [&](const json::Object& method) { return method.get("name").is(name); });
      std::string trigger = from != source_methods.end() ? from->text_or("trigger", kStepTrigger) : kStepTrigger;
      std::vector<std::string> vehicles = from != source_methods.end() ? from->texts("vehicles")
                                                                       : std::vector<std::string>();
      std::erase_if(vehicles, [&](const std::string& mode) { return !contains(modes, mode); });
      encounter_edits::add_method(world, name, trigger);

      if (!vehicles.empty())
      {
         encounter_edits::set_method(world, name, trigger, vehicles);
      }
   }

   for (const std::string& name : conditions)
   {
      encounter_edits::add_condition(world, name);
   }

   if (battle)
   {
      encounter_edits::set_battle(world, *battle);
   }
}

/// A place for a map's new encounter file that nothing has.
std::filesystem::path free_encounter_file(const World& world, const std::string& map,
                                          const std::vector<NewFile>& files)
{
   auto is_taken = [&](const std::filesystem::path& path)
   {
      return world.is_taken(path) || std::ranges::find(files, path, &NewFile::path) != files.end();
   };

   std::filesystem::path path = world.resolve(message(kEncounterFolder, "/", map, ".json"));

   for (int number = kFirstNumber; is_taken(path); number++)
   {
      path = world.resolve(message(kEncounterFolder, "/", map, "_", number, ".json"));
   }

   return path;
}

// -- events -----------------------------------------------------------------------------------------------------------

/// The names of one kind this world's scripts have.
struct Known
{
   std::vector<std::string> scripts;
   std::vector<std::string> flags;
   std::vector<std::string> variables;
};

/// A name something uses, with the list it must be in.
struct Need
{
   const std::vector<std::string> Known::* list;
   json::Value name;
};

/// Whether every name is known; null names nothing.
/// @param known  null: the scripts can't be read, so no name is
bool are_known(const std::vector<Need>& needs, const Known* known)
{
   return std::ranges::all_of(needs, [&](const Need& need)
   {
      const std::string* name = need.name.text();
      return need.name.is_null() || (known != nullptr && name != nullptr && contains(known->*need.list, *name));
   });
}

/// Which warps of the new maps stay: those that lead to an imported map, and land on a warp that stays too.
class KeptWarps
{
public:
   explicit KeptWarps(const NewMaps& maps)
   {
      for (const NewMap& map : maps)
      {
         new_names_.emplace(map.old_name, map.name);
      }

      for (const NewMap& map : maps)
      {
         std::vector<bool>& kept = kept_[map.name];
         std::ranges::for_each(warps_of(map.data),
                               [&](const json::Object* warp) { kept.push_back(target_of(*warp) != nullptr); });
      }

      while (drop_one_way(maps))
      {
      }
   }

   static std::vector<const json::Object*> warps_of(const json::Object& map)
   {
      const json::Object* events = map.child(kEvents);
      return events != nullptr ? events->objects(kWarps) : std::vector<const json::Object*>();
   }

   bool is_kept(const std::string& map, size_t warp) const
   {
      return kept_.at(map)[warp];
   }

   /// A warp with the new name and number of the one it lands on.
   json::Object followed(const json::Object& warp) const
   {
      const std::string& target = *target_of(warp);
      const std::vector<bool>& kept = kept_.at(target);
      json::Object out = warp;
      out.set("to", target);
      out.set("warp", static_cast<int64_t>(std::count(kept.begin(), kept.begin() + warp.integer("warp", 0), true)));
      return out;
   }

private:
   /// The new name of the map a warp leads to, or null when it did not come along.
   const std::string* target_of(const json::Object& warp) const
   {
      auto found = new_names_.find(warp.text_or("to", ""));
      return found != new_names_.end() ? &found->second : nullptr;
   }

   bool lands(const json::Object& warp) const
   {
      const std::vector<bool>& landing = kept_.at(*target_of(warp));
      std::optional<int64_t> number = warp.contains("warp") ? warp.get("warp").whole() : 0;
      return number && *number >= 0 && *number < static_cast<int64_t>(landing.size()) &&
             landing[static_cast<size_t>(*number)];
   }

   /// Drops warps that land on a dropped one.
   /// @return whether there were any
   bool drop_one_way(const NewMaps& maps)
   {
      bool is_changed = false;

      for (const NewMap& map : maps)
      {
         std::vector<const json::Object*> warps = warps_of(map.data);
         std::vector<bool>& kept = kept_[map.name];

         for (size_t i = 0; i < warps.size(); i++)
         {
            if (kept[i] && !lands(*warps[i]))
            {
               kept[i] = false;
               is_changed = true;
            }
         }
      }

      return is_changed;
   }

   std::map<std::string, std::string> new_names_;
   std::map<std::string, std::vector<bool>> kept_;
};

/// Keeps the triggers or signs whose names are known.
/// @return how many went
int keep_known(json::Object& events, const std::string& kind, const Known* known)
{
   const json::Array* listed = events.array(kind);
   json::Array kept;
   int dropped = 0;

   for (const json::Value& entry : listed != nullptr ? *listed : json::Array())
   {
      const json::Object* event = entry.object();
      std::vector<Need> needs;

      if (event != nullptr)
      {
         needs.push_back({&Known::scripts, event->get("script")});
         needs.push_back(kind == "signs" ? Need{&Known::flags, event->get("flag")}
                                         : Need{&Known::variables, event->get("var")});
      }

      if (event != nullptr && known != nullptr && are_known(needs, known))
      {
         kept.add(entry);
      }
      else
      {
         dropped++;
      }
   }

   events.set(kind, std::move(kept));
   return dropped;
}

/// Keeps the events of a map that still lead somewhere.
/// @return how many went
int keep_events(NewMap& map, const KeptWarps& warps, const Known* known)
{
   if (map.data.child(kEvents) == nullptr)
   {
      return 0;
   }

   json::Object events = *map.data.child(kEvents);
   std::vector<const json::Object*> listed = events.objects(kWarps);
   json::Array kept;
   int dropped = 0;

   for (size_t i = 0; i < listed.size(); i++)
   {
      if (warps.is_kept(map.name, i))
      {
         kept.add(warps.followed(*listed[i]));
      }
      else
      {
         dropped++;
      }
   }

   events.set(kWarps, std::move(kept));
   dropped += keep_known(events, "triggers", known);
   dropped += keep_known(events, "signs", known);

   for (const std::string& kind : events.keys())
   {
      if (!events.get(kind).is_truthy())
      {
         events.remove(kind);
      }
   }

   if (events.empty())
   {
      map.data.remove(kEvents);
   }
   else
   {
      map.data.set(kEvents, std::move(events));
   }

   return dropped;
}

// -- objects ----------------------------------------------------------------------------------------------------------

/// Turns the "overrides" of older worlds into pages. Of overrides the first that holds counts, of pages the last, so
/// their order turns around.
void make_pages(json::Object& object)
{
   json::Value overrides = object.get(kOverrides);
   object.remove(kOverrides);

   if (overrides.array() == nullptr)
   {
      return;
   }

   std::vector<json::Value> pages;

   for (const json::Object* one : overrides.array()->objects())
   {
      if (one->contains("flag"))
      {
         json::Object page = {{"when", json::Object{{"flag", one->get("flag")}}}};

         for (const auto& [key, value] : *one)
         {
            if (key != "flag")
            {
               page.set(key, value);
            }
         }

         pages.emplace_back(std::move(page));
      }
   }

   if (!pages.empty())
   {
      std::vector<json::Value>& all = object.array_or_new(kPages).edit_all();
      all.insert(all.end(), pages.rbegin(), pages.rend());
   }
}

/// Adds the flags the steps of a route set or clear.
void add_route_flags(std::vector<Need>& needs, const json::Object& walker)
{
   constexpr size_t kFlagStepWords = 2;
   const json::Object* route = walker.child("route");

   for (const std::string& step : route != nullptr ? route->texts("steps") : std::vector<std::string>())
   {
      std::istringstream stream(step);
      std::vector<std::string> words;

      for (std::string word; stream >> word;)
      {
         words.push_back(word);
      }

      if (words.size() == kFlagStepWords && (words[0] == "set" || words[0] == "clear"))
      {
         needs.push_back({&Known::flags, words[1]});
      }
   }
}

std::vector<Need> needs_of(const json::Object& object)
{
   std::vector<Need> needs = {{&Known::scripts, object.get("script")}, {&Known::flags, object.get("flag")}};
   add_route_flags(needs, object);

   if (const json::Object* spotter = object.child("spotter"))
   {
      needs.push_back({&Known::flags, spotter->get("until")});
   }

   for (const json::Object* page : object.objects(kPages))
   {
      const json::Object* when = page->child("when");
      needs.push_back({&Known::flags, when != nullptr ? when->get("flag") : json::Value()});
      needs.push_back({&Known::variables, when != nullptr ? when->get("var") : json::Value()});
      needs.push_back({&Known::scripts, page->get("script")});
      add_route_flags(needs, *page);
   }

   return needs;
}

/// Keeps the objects of a map whose names are known.
/// @return how many went
int keep_objects(json::Object& map, const Known* known)
{
   if (map.get(kObjects).is_null())
   {
      return 0;
   }

   if (map.array(kObjects) == nullptr)
   {
      map.remove(kObjects);
      return 1;
   }

   json::Array listed = *map.array(kObjects);
   json::Array kept;

   for (json::Value entry : listed)
   {
      if (json::Object* object = entry.edit_object())
      {
         make_pages(*object);

         if (are_known(needs_of(*object), known))
         {
            kept.add(std::move(entry));
         }
      }
   }

   int dropped = static_cast<int>(listed.size() - kept.size());

   if (kept.empty())
   {
      map.remove(kObjects);
   }
   else
   {
      map.set(kObjects, std::move(kept));
   }

   return dropped;
}

// -- override sets ----------------------------------------------------------------------------------------------------

/// Keeps the override sets of a map that last through a known flag or variable, under names no other set has.
/// @param taken  the names of the world's sets; gets the new ones
/// @param lines  gets a line for each set with another name
/// @return how many went
int keep_sets(json::Object& map, const Known* known, std::set<std::string>& taken, std::vector<std::string>& lines)
{
   if (map.array(kSets) == nullptr)
   {
      return 0;
   }

   json::Array kept;
   int dropped = 0;

   for (const json::Object* listed : map.objects(kSets))
   {
      const json::Object* persists = listed->child("persist");
      bool has_flag = persists != nullptr && persists->contains("flag");
      Need need = has_flag ? Need{&Known::flags, persists->get("flag")}
                           : Need{&Known::variables, persists != nullptr ? persists->get("var") : json::Value()};

      // One that lasts must say through what.
      if (persists != nullptr && (need.name.is_null() || !are_known({need}, known)))
      {
         dropped++;
         continue;
      }

      json::Object set = *listed;
      std::string name = json::words(set.get("name"));
      std::string new_name = name;

      for (int number = kFirstNumber; taken.contains(new_name); number++)
      {
         new_name = message(name, "_", number);
      }

      if (new_name != name)
      {
         set.set("name", new_name);
         lines.push_back(message("override set ", name, " is ", new_name, " here (another map has ", name,
                                 "); its scripts are not imported"));
      }

      taken.insert(new_name);
      kept.add(std::move(set));
   }

   if (kept.empty())
   {
      map.remove(kSets);
   }
   else
   {
      map.set(kSets, std::move(kept));
   }

   return dropped;
}

/// The names of the override sets of the world's maps.
std::set<std::string> set_names(World& world)
{
   std::set<std::string> names;

   for (const std::string& map : world.map_names())
   {
      if (!world.map_problem(map))
      {
         for (const json::Object* set : world.map(map).data().objects(kSets))
         {
            names.insert(json::words(set->get("name")));
         }
      }
   }

   return names;
}

} // namespace

// -- parts ------------------------------------------------------------------------------------------------------------

std::vector<std::string> encounters(World& world, World& source, NewMaps& maps, std::vector<NewFile>& files)
{
   std::vector<std::pair<NewMap*, json::Array>> tables;
   std::vector<std::string> methods;
   std::vector<std::string> conditions;

   for (NewMap& map : maps)
   {
      map.data.remove(encounter_edits::kEncounters);
      const Document* file = encounter_edits::file(source, map.old_name);

      if (file == nullptr)
      {
         continue;
      }

      tables.emplace_back(&map, own_tables(source, *file));

      for (const json::Object* table : tables.back().second.objects())
      {
         methods.push_back(table->text_or("method", ""));

         for (const json::Object* entry : table->objects(encounter_edits::kEntries))
         {
            std::vector<std::string> used = conditions_of(*entry);
            conditions.insert(conditions.end(), used.begin(), used.end());
         }
      }
   }

   if (tables.empty())
   {
      return {};
   }

   const json::Object& data = world.file().data();
   std::vector<std::string> known_methods = encounter_edits::method_names(data);
   std::vector<std::string> known_conditions = encounter_edits::conditions(data);
   methods = lacking(distinct(methods), known_methods);
   conditions = lacking(distinct(conditions), known_conditions);

   if (known_methods.size() + methods.size() > static_cast<size_t>(encounter_compiler::kMaxMethods))
   {
      throw DocumentError(message("the world would have more than ", encounter_compiler::kMaxMethods,
                                  " encounter methods"));
   }

   if (known_conditions.size() + conditions.size() > static_cast<size_t>(encounter_compiler::kMaxConditions))
   {
      throw DocumentError(message("the world would have more than ", encounter_compiler::kMaxConditions,
                                  " encounter conditions"));
   }

   std::filesystem::path folder = world.file().path().parent_path();
   std::optional<std::string> own_battle = encounter_edits::battle_file(data);
   std::optional<std::string> their_battle = encounter_edits::battle_file(source.file().data());
   std::optional<std::string> battle;
   std::vector<std::string> notes;

   if (their_battle && data.get("battle").is_null())
   {
      battle = relative_path(source.resolve(*their_battle), folder);
   }
   else if (their_battle && (!own_battle || world.resolve(*own_battle) != source.resolve(*their_battle)))
   {
      notes.emplace_back("encounters: species are checked against this world's battle data (the source names other)");
   }

   if (!methods.empty() || !conditions.empty() || battle)
   {
      std::vector<json::Object> source_methods = encounter_edits::methods(source.file().data());
      add_encounter_names(world.file().edit_data(), source_methods, methods, conditions, battle);
   }

   if (!methods.empty())
   {
      notes.push_back("encounter methods " + join(methods, ", "));
   }

   if (!conditions.empty())
   {
      notes.push_back("encounter conditions " + join(conditions, ", "));
   }

   if (battle)
   {
      notes.push_back(message("battle data ", *battle, " (from the source world)"));
   }

   std::vector<std::string> names;

   for (auto& [map, listed] : tables)
   {
      std::filesystem::path path = free_encounter_file(world, map->name, files);
      map->data.set(encounter_edits::kEncounters, relative_path(path, folder / kMapFolder));
      files.push_back({{{"schema", encounter_compiler::kSchema}, {"id", path.stem().string()},
                        {encounter_edits::kTables, std::move(listed)}}, path});
      names.push_back(map->name);
   }

   notes.insert(notes.begin(), "encounters: tables of " + join(names, ", "));
   return {join(notes, "; ")};
}

std::vector<std::string> events(World& world, const WorldScripts::Names& names, NewMaps& maps)
{
   Known all = {names.scripts, names.flags, names.variable_names()};
   const Known* known = names.problem ? nullptr : &all;
   std::vector<std::string> lines;

   for (NewMap& map : maps)
   {
      if (const std::string* area = map.data.text("area"))
      {
         auto root = std::ranges::find(maps, *area, &NewMap::old_name);

         if (root != maps.end())
         {
            map.data.set("area", root->name);
         }
         else
         {
            lines.push_back(message("map ", map.name, ": its area ", json::repr(*area),
                                    " was not imported; it is its own area now"));
            map.data.remove("area");
         }
      }
   }

   KeptWarps warps(maps);
   std::set<std::string> taken = set_names(world);
   std::vector<std::string> set_lines;
   int events = 0;
   int objects = 0;
   int sets = 0;

   for (NewMap& map : maps)
   {
      events += keep_events(map, warps, known);
      objects += keep_objects(map.data, known);
      sets += keep_sets(map.data, known, taken, set_lines);
   }

   auto left_out = [&](const std::string& what, int count, const std::string& reason)
   {
      if (count > 0)
      {
         lines.push_back(message(what, ": ", count, " left out (", names.problem.value_or(reason), ")"));
      }
   };

   left_out("events", events, "they name maps not imported, or scripts, flags or variables this world lacks");
   left_out("objects", objects, "they name scripts, flags or variables this world lacks");
   lines.insert(lines.end(), set_lines.begin(), set_lines.end());
   left_out("override sets", sets,
            "they persist through flags or variables this world's scripts manifest lacks");
   return lines;
}

std::vector<std::string> locations(World& world, const World& source, NewMaps& maps)
{
   json::Object own = location_edits::locations(world.file().data());
   json::Object theirs = location_edits::locations(source.file().data());
   json::Object own_styles = location_edits::styles(world.file().data());
   json::Object their_styles = location_edits::styles(source.file().data());
   std::vector<std::string> wanted;
   std::vector<std::string> lost;
   std::vector<std::string> lines;

   for (NewMap& map : maps)
   {
      const std::string* key = map.data.text(kLocation);

      if (key == nullptr || own.contains(*key))
      {
         continue;
      }

      if (theirs.child(*key) == nullptr)
      {
         lost.push_back(map.name);
         map.data.remove(kLocation);
      }
      else
      {
         wanted.push_back(*key);
      }
   }

   wanted = distinct(wanted);

   if (!lost.empty())
   {
      lines.push_back(message("locations: maps ", join(lost, ", "),
                              " named a location the source lacks; they are in none"));
   }

   if (wanted.empty())
   {
      return lines;
   }

   if (own.size() + wanted.size() > kMaxLocations)
   {
      throw DocumentError(message("the world would have more than ", kMaxLocations, " locations"));
   }

   std::filesystem::path folder = world.file().path().parent_path();
   auto moved = [&](const std::string& path) { return relative_path(source.resolve(path), folder); };
   std::vector<std::string> styles;
   std::vector<std::string> conditions;
   json::Object copies;

   for (const std::string& key : wanted)
   {
      json::Object location = *theirs.child(key);
      std::string banner = location.text_or("banner", "");

      if (!banner.empty() && !own_styles.contains(banner) && !contains(styles, banner))
      {
         if (their_styles.child(banner) != nullptr)
         {
            styles.push_back(banner);
         }
         else
         {
            location.remove("banner");
         }
      }

      json::Object* preview = location.edit_child("preview");
      json::Array* sequences = preview != nullptr ? preview->edit_array("sequences") : nullptr;

      for (size_t i = 0; sequences != nullptr && i < sequences->size(); i++)
      {
         json::Object* sequence = sequences->edit(i).edit_object();

         if (sequence == nullptr)
         {
            continue;
         }

         if (const std::string* file = sequence->text("sequence"))
         {
            sequence->set("sequence", moved(*file));
         }

         std::vector<std::string> named = location_edits::conditions(sequence->get("when"));
         conditions.insert(conditions.end(), named.begin(), named.end());
      }

      copies.set(key, std::move(location));
   }

   json::Object& data = world.file().edit_data();
   std::vector<std::string> known = data.texts(kConditions);

   for (const json::Object* condition : data.objects(kConditions))
   {
      known.push_back(condition->text_or("name", ""));
   }

   conditions = lacking(distinct(conditions), known);

   for (const std::string& name : styles)
   {
      json::Object style = *their_styles.child(name);

      if (const std::string* frame = style.text("frame"))
      {
         style.set("frame", moved(*frame));
      }

      data.child_or_new(location_edits::kStyles).set(name, std::move(style));
   }

   for (const std::string& condition : conditions)
   {
      data.array_or_new(kConditions).add(condition);
   }

   for (const std::string& key : wanted)
   {
      data.child_or_new(location_edits::kLocations).set(key, copies.get(key));
   }

   lines.push_back(message("locations ", join(wanted, ", "),
                           styles.empty() ? "" : message(" (banner styles ", join(styles, ", "), ")"),
                           conditions.empty() ? "" : message(" (encounter conditions ", join(conditions, ", "), ")")));
   return lines;
}

} // namespace jasper::imported_parts
