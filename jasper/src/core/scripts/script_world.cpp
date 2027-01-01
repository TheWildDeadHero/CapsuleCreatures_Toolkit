/// @file
/// See script_world.h.
#include "scripts/script_world.h"

#include "compilers/world_rules.h"
#include "compilers/world_tree.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"
#include "worlds/map_format.h"

namespace jasper
{

namespace
{

constexpr const char* kDefaultVehicle = "foot";

/// The words of a route step that sets or clears a flag.
constexpr size_t kFlagStepWords = 2;

ScriptWorld::Names names_in(const json::Value& listed, const char* key)
{
   ScriptWorld::Names names;

   for (const json::Object* entry :
        listed.array() != nullptr ? listed.array()->objects() : std::vector<const json::Object*>())
   {
      names.push_back(json::words(entry->get(key)));
   }

   return names;
}

/// The objects in a list of every one of some objects.
std::vector<const json::Object*> below(const std::vector<const json::Object*>& levels, const char* key)
{
   std::vector<const json::Object*> found;

   for (const json::Object* level : levels)
   {
      std::vector<const json::Object*> more = level->objects(key);
      found.insert(found.end(), more.begin(), more.end());
   }

   return found;
}

} // namespace

ScriptWorld ScriptWorld::read(const json::Object& world, const Load& load)
{
   ScriptWorld made;
   json::Object maps = world.child("maps") != nullptr ? *world.child("maps") : json::Object();
   made.maps = maps.keys();
   json::Array classes = {kDefaultVehicle};

   if (world.contains("vehicle_classes"))
   {
      classes = world.array("vehicle_classes") != nullptr ? *world.array("vehicle_classes") : json::Array();
   }

   for (const json::Value& entry : classes)
   {
      made.vehicles.push_back(json::words(entry.object() != nullptr ? entry.object()->get("name") : entry));
   }

   json::Object behavior;
   behavior.set("name", std::string(kDefaultBehavior));
   json::Array behaviors = {behavior};
   made.lists["behaviors"] = names_in(world.get("behaviors", behaviors), "name");
   made.lists["object_kinds"] = world_rules::object_kinds(world);
   made.lists["map_tags"] = world_rules::map_tags(world);
   made.flight_points = FlightPoint::read(world, made.maps);
   made.darkest = static_cast<int>(world_rules::darkness_levels(world).size());

   if (const json::Object* plots = world.child("plots"))
   {
      made.plots = names_in(plots->get("places"), "name");
      made.crops = names_in(plots->get("crops"), "id");
   }

   for (const auto& [name, path] : maps)
   {
      if (std::optional<json::Object> map = load(json::words(path)))
      {
         made.read_map(*map);
      }
   }

   made.read_tree(world);
   return made;
}

void ScriptWorld::note_field(const json::Object& fields)
{
   const bool* escapes = fields.get("escape_point").flag();
   has_escape = has_escape || (escapes != nullptr && *escapes);
   is_dark = is_dark || fields.integer("darkness", 0) > 0;
}

void ScriptWorld::note(ScriptName::Kind kind, const json::Value& name)
{
   if (name.text() != nullptr)
   {
      uses.insert({kind, *name.text()});
   }
}

void ScriptWorld::read_map(const json::Object& map)
{
   using Kind = ScriptName::Kind;
   note_field(map);

   for (const json::Object* set : map.objects("override_sets"))
   {
      override_sets.push_back(json::words(set->get("name")));

      for (Kind kind : {Kind::Flag, Kind::Variable})
      {
         const json::Object* persist = set->child("persist");

         if (const json::Value* name = persist != nullptr ? persist->find(ScriptName::word_of(kind)) : nullptr)
         {
            uses.insert({kind, json::words(*name)});
         }
      }
   }

   std::vector<const json::Object*> objects = map.objects("objects");
   std::vector<const json::Object*> users = objects;

   if (const json::Object* events = map.child("events"))
   {
      for (const char* key : {"triggers", "signs"})
      {
         std::vector<const json::Object*> more = events->objects(key);
         users.insert(users.end(), more.begin(), more.end());
      }
   }

   for (const json::Object* page : below(objects, "pages"))
   {
      if (const json::Object* condition = page->child("when"))
      {
         users.push_back(condition);
      }
   }

   for (const json::Object* user : users)
   {
      note(Kind::Flag, user->get("flag"));
      note(Kind::Variable, user->get("var"));
   }

   for (const json::Object* object : objects)
   {
      if (const json::Object* spotter = object->child("spotter"))
      {
         note(Kind::Flag, spotter->get("until"));
      }

      const json::Object* route = object->child("route");

      for (const std::string& step : route != nullptr ? route->texts("steps") : Names())
      {
         Names words = split(single_spaced(step), ' ');

         if (words.size() == kFlagStepWords && (words[0] == "set" || words[0] == "clear"))
         {
            note(Kind::Flag, words[1]);
         }
      }
   }
}

void ScriptWorld::read_tree(const json::Object& world)
{
   std::vector<const json::Object*> worlds = world.objects(WorldTree::kKey);
   std::vector<const json::Object*> regions = below(worlds, "regions");
   std::vector<const json::Object*> subregions = below(regions, "subregions");

   for (const auto& [kind, found] : {std::pair("world", &worlds), std::pair("region", &regions),
                                     std::pair("subregion", &subregions)})
   {
      Names& named = levels[kind];

      for (const json::Object* level : *found)
      {
         named.push_back(json::words(level->get("name")));
         const json::Object* rules = level->child("rules");

         if (const json::Object* field = rules != nullptr ? rules->child("field") : nullptr)
         {
            note_field(*field);
         }
      }

      named = distinct(named);
   }
}

} // namespace jasper
