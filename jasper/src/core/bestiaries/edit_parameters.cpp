/// @file
/// Changes of a bestiary's parameters, values and areas; see bestiary_edits.h.
#include <algorithm>

#include "battles/entry_tools.h"
#include "bestiaries/bestiary_edits.h"
#include "bestiaries/bestiary_uses.h"
#include "bestiaries/edit_parts.h"
#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::bestiary_edits
{

namespace
{

using namespace parts;
namespace words = bestiaries;
using battle_edits::deny;
using words::kAreas;
using words::kDefault;
using words::kKind;
using words::kMaps;
using words::kName;
using words::kParameters;

void check_settings(const std::string& kind, const std::vector<std::string>& settings)
{
   std::vector<std::string> allowed = settings_of(kind);
   std::vector<std::string> unknown = without(settings, allowed);

   if (!unknown.empty())
   {
      std::ranges::sort(unknown);
      deny("a ", kind, " parameter has no ", join(unknown, ", "), " (it takes: ", join(allowed, ", "), ")");
   }
}

bool names_it(const json::Value& value, const std::string& name)
{
   return value.is(name) || (value.array() != nullptr && value.array()->contains(name));
}

/// The name of the habitat function, or nothing.
OptionalText habitat_of(const Bestiary& bestiary)
{
   const json::Object* habitat = bestiary.function(words::kHabitat);
   return habitat != nullptr ? battle_edits::text_in(*habitat, kName) : std::nullopt;
}

/// The values and defaults that name an area.
std::vector<std::string> users_of_area(const Bestiary& bestiary, const std::string& name)
{
   std::vector<std::string> naming = bestiary_uses::parameters_of(bestiary.data(), words::kArea);
   const json::Object* values = bestiary.data().child(words::kValues);
   std::vector<std::string> users;

   for (size_t i = 0; values != nullptr && i < values->size(); i++)
   {
      const auto& [key, own] = *(values->begin() + static_cast<std::ptrdiff_t>(i));

      for (const std::string& parameter : naming)
      {
         if (own.object() != nullptr && names_it(own.object()->get(parameter), name))
         {
            users.push_back(message(key, " ", parameter));
         }
      }
   }

   for (const json::Object* parameter : bestiary.parameters())
   {
      std::string own = parameter->text_or(kName, "");

      if (contains(naming, own) && names_it(parameter->get(kDefault), name))
      {
         users.push_back(message("parameter ", own, " default"));
      }
   }

   return users;
}

} // namespace

const std::vector<std::string>& parameter_kinds()
{
   static const std::vector<std::string> kKinds = []
   {
      std::vector<std::string> kinds = words::item_kinds();
      kinds.push_back(words::kList);
      return kinds;
   }();
   return kKinds;
}

std::vector<std::string> settings_of(const std::string& kind)
{
   if (!contains(parameter_kinds(), kind))
   {
      deny("unknown parameter kind ", json::repr(kind), " (kinds: ", join(parameter_kinds(), ", "), ")");
   }

   const std::set<std::string>& keys = words::keys_of(kind);
   return without({keys.begin(), keys.end()}, {kName, kKind});
}

void add_parameter(Bestiary& bestiary, const std::string& parameter, const std::string& kind,
                   const json::Object& settings, const Place& place)
{
   std::string name = clean(parameter, "parameter");
   refuse_taken(names_in(bestiary.parameters()), name, "a parameter");
   check_settings(kind, settings.keys());
   json::Object made = {{kName, name}, {kKind, kind}};

   for (const auto& [key, value] : settings)
   {
      made.set(key, value);
   }

   bestiary.change(message("Add parameter ", name), [&](json::Object& data)
   {
      insert(data.array_or_new(kParameters), made, place);
   });
}

int remove_parameter(Bestiary& bestiary, const std::string& name)
{
   bestiary.parameter(name);
   int count = 0;
   bestiary.change(message("Remove parameter ", name), [&](json::Object& data)
   {
      remove(data, kParameters, name);
      drop_subject(data, name);
      count = drop_values(data, name);
   });
   return count;
}

int rename_parameter(Bestiary& bestiary, const std::string& old, const std::string& new_name)
{
   std::string name = clean(new_name, "parameter");
   bestiary.parameter(old);

   if (name == old)
   {
      return 0;
   }

   refuse_taken(names_in(bestiary.parameters()), name, "a parameter");
   int count = 0;
   bestiary.change(message("Rename parameter ", old), [&](json::Object& data)
   {
      part(data, kParameters, old).set(kName, name);
      count = rename_values(data, old, name);
      rename_subject(data, old, name);
   });
   return count;
}

int move_parameter(Bestiary& bestiary, const std::string& name, int by)
{
   bestiary.parameter(name);
   return swap(bestiary, message("Move parameter ", name), kParameters,
               index_of(names_in(bestiary.parameters()), name), by);
}

int set_parameter(Bestiary& bestiary, const std::string& name, const OptionalText& kind, const json::Object& settings,
                  bool drops_values)
{
   std::string wanted = kind.value_or(bestiary.parameter(name).text_or(kKind, ""));
   std::vector<std::string> given;

   for (const auto& [key, value] : settings)
   {
      if (!value.is_null())
      {
         given.push_back(key);
      }
   }

   check_settings(wanted, given);
   int count = 0;
   bestiary.change(message("Parameter ", name), [&](json::Object& data)
   {
      json::Object& parameter = part(data, kParameters, name);

      if (!parameter.get(kKind).is(wanted))
      {
         for (const std::string& key : without(parameter.keys(), {kName, kKind, words::kStorage}))
         {
            parameter.remove(key);
         }

         parameter.set(kKind, wanted);
      }

      for (const auto& [key, value] : settings)
      {
         battle_edits::put(parameter, key, value);
      }

      count = drops_values ? drop_values(data, name) : 0;
   });
   return count;
}

void set_value(Bestiary& bestiary, const std::string& key, const std::string& parameter, const json::Value& value)
{
   bestiary.entry(key);
   bestiary.parameter(parameter);
   bestiary.change(message(key, " ", parameter), [&](json::Object& data)
   {
      if (!value.is_null())
      {
         values(data).child_or_new(key).set(parameter, value);
         return;
      }

      if (json::Object* own = values(data).edit_child(key))
      {
         own->remove(parameter);
      }

      tidy(data, key);
   });
}

// -- areas ------------------------------------------------------------------------------------------------------------

void add_area(Bestiary& bestiary, const std::string& area, const std::vector<std::string>& maps)
{
   std::string name = clean(area, "area");
   refuse_taken(bestiary.area_names(), name, "an area");
   bestiary.change(message("Add area ", name), [&](json::Object& data)
   {
      data.array_or_new(kAreas).add(json::Object{{kName, name}, {kMaps, json::Array::of(maps)}});
   });
}

void remove_area(Bestiary& bestiary, const std::string& name)
{
   bestiary.area(name);

   if (std::vector<std::string> users = users_of_area(bestiary, name); !users.empty())
   {
      deny("area ", json::repr(name), " is still used by: ", join(users, ", "));
   }

   OptionalText habitat = habitat_of(bestiary);
   bestiary.change(message("Remove area ", name), [&](json::Object& data)
   {
      remove(data, kAreas, name);

      for (const std::string& key : habitat ? values(data).keys() : std::vector<std::string>())
      {
         json::Object* own = values(data).edit_child(key);
         json::Object* changes = own != nullptr ? own->edit_child(*habitat) : nullptr;

         for (const char* list : {words::kAdd, words::kRemove})
         {
            if (json::Array* areas = changes != nullptr ? changes->edit_array(list) : nullptr)
            {
               remove_text(*areas, name);
            }
         }

         tidy_override(data, key, *habitat);
      }
   });
}

int rename_area(Bestiary& bestiary, const std::string& old, const std::string& new_name)
{
   std::string name = clean(new_name, "area");
   bestiary.area(old);

   if (name == old)
   {
      return 0;
   }

   refuse_taken(bestiary.area_names(), name, "an area");
   std::vector<std::string> naming = bestiary_uses::parameters_of(bestiary.data(), words::kArea);
   OptionalText habitat = habitat_of(bestiary);
   int count = 0;
   auto follow = [&](json::Object& from, const std::string& key)
   {
      if (!names_it(from.get(key), old))
      {
         return;
      }

      count++;

      if (json::Array* list = from.edit_array(key))
      {
         rename_text(*list, old, name);
      }
      else
      {
         from.set(key, name);
      }
   };
   bestiary.change(message("Rename area ", old), [&](json::Object& data)
   {
      part(data, kAreas, old).set(kName, name);

      for (json::Object* parameter : battle_edits::edit_objects(data, kParameters))
      {
         if (contains(naming, parameter->text_or(kName, "")))
         {
            follow(*parameter, kDefault);
         }
      }

      for (json::Object* own : all_values(data))
      {
         for (const std::string& parameter : naming)
         {
            follow(*own, parameter);
         }

         if (json::Object* changes = habitat ? own->edit_child(*habitat) : nullptr)
         {
            follow(*changes, words::kAdd);
            follow(*changes, words::kRemove);
         }
      }
   });
   return count;
}

int move_area(Bestiary& bestiary, const std::string& name, int by)
{
   bestiary.area(name);
   return swap(bestiary, message("Move area ", name), kAreas, index_of(bestiary.area_names(), name), by);
}

void set_area_maps(Bestiary& bestiary, const std::string& name, const std::vector<std::string>& maps)
{
   bestiary.area(name);
   bestiary.change(message("Area ", name, " maps"), [&](json::Object& data)
   {
      part(data, kAreas, name).set(kMaps, json::Array::of(distinct(maps)));
   });
}

void set_area_map(Bestiary& bestiary, const std::string& name, const std::string& map, bool is_in)
{
   std::vector<std::string> maps = maps_of(bestiary.area(name));

   if (is_in)
   {
      maps.push_back(map);
   }
   else
   {
      std::erase(maps, map);
   }

   set_area_maps(bestiary, name, maps);
}

} // namespace jasper::bestiary_edits
