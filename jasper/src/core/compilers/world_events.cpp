/// @file
/// See world_events.h.
#include "compilers/world_events.h"

#include "compilers/movement_rules.h"
#include "compilers/world_rules.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper
{

using manifests::refuse;

namespace
{

/// Refuses maps or objects whose constants would be the same.
void check_constants(const NamedMaps& maps, const WorldObjects& objects)
{
   std::map<std::string, std::string> taken;

   for (const auto& [name, map] : maps)
   {
      auto [other, is_new] = taken.emplace(constant_name(name), name);

      if (!is_new)
      {
         refuse("maps ", json::repr(other->second), " and ", json::repr(name), " both become MAP_", other->first,
                " in world_ids.h; rename one");
      }
   }

   taken.clear();

   for (const auto& [name, map] : maps)
   {
      for (const ObjectRecord& object : objects.maps.at(name).objects)
      {
         std::string constant = message("OBJ_", constant_name(name), "_", constant_name(object.name));
         std::string shown = message("map ", json::repr(name), " object ", json::repr(object.name));
         auto [other, is_new] = taken.emplace(constant, shown);

         if (!is_new)
         {
            refuse(shown, " and ", other->second, " both become ", constant, " in world_ids.h; rename one");
         }
      }
   }
}

} // namespace

WorldEvents WorldEvents::compile(const json::Object& world, const NamedMaps& maps, const WorldNames& names)
{
   WorldEvents compiled;
   compiled.events = compile_events(maps, names);
   compiled.hooks = StepHook::read(world.get("step_hooks"));
   compiled.objects = compile_objects(maps, names, world_rules::object_kinds(world), VehicleClass::names(world));
   check_constants(maps, compiled.objects);
   return compiled;
}

std::string constant_name(const std::string& name)
{
   constexpr uint32_t kFirstOther = 0x80;   // The first code point that is not ASCII.
   std::string shown;

   for (uint32_t point : code_points(name))
   {
      char c = point < kFirstOther ? static_cast<char>(point) : '_';
      bool is_digit = c >= '0' && c <= '9';
      bool is_small = c >= 'a' && c <= 'z';
      bool is_capital = c >= 'A' && c <= 'Z';
      shown += is_small ? static_cast<char>(c - 'a' + 'A') : is_digit || is_capital ? c : '_';
   }

   return shown.empty() ? "_" : shown;
}

} // namespace jasper
