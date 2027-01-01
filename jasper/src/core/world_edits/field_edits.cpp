/// @file
/// See field_edits.h.
#include "world_edits/field_edits.h"

#include <algorithm>
#include <functional>

#include "documents/document.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/battle_targets.h"
#include "worlds/world.h"
#include "worlds/world_regions.h"

namespace jasper::field_edits
{

namespace
{

/// @name The keys of a map and of an object
///@{
constexpr const char* kDarkness = "darkness";
constexpr const char* kTags = "tags";
constexpr const char* kKind = "kind";
constexpr const char* kEscape = "escape_point";
///@}

/// What messages call the map being changed.
constexpr const char* kWhere = "map";

constexpr const char* kDefaultFacing = "down";
constexpr const char* kNoMatch = "";

const std::vector<std::string> kFlightFields = {"label", "map", "x", "y", "facing"};

/// The rules of the worlds tree that use the names of a list.
std::vector<std::string> tree_rules(const std::string& key)
{
   if (key == kMapTags)
   {
      return {kTags};
   }

   return key == kMapKinds ? std::vector<std::string>{kKind, kFades} : std::vector<std::string>();
}

std::vector<std::string> map_names(const json::Object& world)
{
   const json::Object* maps = world.child("maps");
   return maps != nullptr ? maps->keys() : std::vector<std::string>();
}

/// Runs a change; refuses it when the lists compiled before it and don't after it.
void guarded(json::Object& world, const std::function<void()>& change)
{
   bool was_broken = problem(world).has_value();
   change();

   if (std::optional<std::string> found = problem(world); found && !was_broken)
   {
      throw DocumentError(*found);
   }
}

/// What a function gives, or nothing of it when the world's list is damaged.
template <typename Read>
auto or_none(const Read& read) -> decltype(read())
{
   try
   {
      return read();
   }
   catch (const StudioError&)
   {
      return {};
   }
}

/// Calls a function with each map that can be read.
void for_each_map(World& world, const std::function<void(const std::string&, Document&)>& work)
{
   for (const std::string& name : world.map_names())
   {
      if (!world.map_problem(name))
      {
         work(name, world.map(name));
      }
   }
}

/// The maps a test is true of.
std::vector<std::string> maps_where(World& world, const std::function<bool(const json::Object&)>& test)
{
   std::vector<std::string> found;

   for_each_map(world, [&](const std::string& name, const Document& map)
   {
      if (test(map.data()))
      {
         found.push_back(name);
      }
   });

   return found;
}

void append(std::vector<std::string>& to, const std::vector<std::string>& more)
{
   to.insert(to.end(), more.begin(), more.end());
}

/// Where a name is in a list of the world.
size_t position_of(const json::Array& list, const std::string& key, const std::string& name)
{
   int position = list.index_of(name);

   if (position < 0)
   {
      throw DocumentError(message("no ", json::repr(name), " in ", key));
   }

   return static_cast<size_t>(position);
}

/// Renames a name where a map uses it.
void rename_uses(json::Object& map, const std::string& key, const std::string& old_name, const std::string& name)
{
   if (key == kMapKinds)
   {
      if (kind(map) == old_name)
      {
         map.set(kKind, name);
      }

      // A map may have fade rules of its own in a world with a worlds tree.
      if (json::Value* own_fades = map.edit(kFades))
      {
         world_regions::rename_in_fades(*own_fades, old_name, name);
      }
   }
   else if (key == kObjectKinds)
   {
      json::Array* objects = map.edit_array("objects");

      for (size_t i = 0; objects != nullptr && i < objects->size(); i++)
      {
         json::Object* object = objects->edit(i).edit_object();

         if (object != nullptr && object->get(kKind).is(old_name))
         {
            object->set(kKind, name);
         }
      }
   }
   else if (json::Array* listed = map.edit_array(kTags); listed != nullptr && listed->contains(old_name))
   {
      listed->edit(static_cast<size_t>(listed->index_of(old_name))) = name;
   }
}

} // namespace

std::optional<std::string> problem(const json::Object& world)
{
   try
   {
      world_rules::object_kinds(world);
      world_rules::map_tags(world);
      world_rules::fade_rules(world);
      world_rules::darkness_levels(world);
      FlightPoint::read(world, map_names(world));
      return std::nullopt;
   }
   catch (const StudioError& e)
   {
      return e.what();
   }
}

// -- lists of names ---------------------------------------------------------------------------------------------------

std::vector<std::string> names(const json::Object& world, const std::string& key)
{
   return or_none([&]
   {
      return key == kObjectKinds ? world_rules::object_kinds(world)
                                 : key == kMapTags ? world_rules::map_tags(world) : world_rules::map_kinds(world);
   });
}

void add(json::Object& world, const std::string& key, const std::string& given)
{
   std::string name = trimmed(given);

   if (name.empty())
   {
      throw DocumentError("a name is needed");
   }

   if (world.array_or_new(key).contains(name))
   {
      throw DocumentError(message("there is already ", json::repr(name), " in ", key));
   }

   guarded(world, [&] { world.edit_array(key)->add(name); });
}

std::vector<std::string> users_of(World& world, const std::string& key, const std::string& name)
{
   const json::Object& data = world.file().data();
   std::vector<std::string> users;

   if (key == kMapKinds)
   {
      users = maps_where(world, [&](const json::Object& map) { return map.get(kKind).is(name); });

      for (const std::string& map : maps_where(world, [&](const json::Object& map)
                                               { return world_regions::do_fades_name(map.get(kFades), name); }))
      {
         users.push_back(map + " fade rules");
      }

      std::vector<const json::Object*> rules = fades(data);

      for (size_t i = 0; i < rules.size(); i++)
      {
         if (rules[i]->get(kFadeFields[0]).is(name) || rules[i]->get(kFadeFields[1]).is(name))
         {
            users.push_back(message("fade rule ", i + 1));
         }
      }
   }
   else if (key == kObjectKinds)
   {
      for_each_map(world, [&](const std::string& map, const Document& file)
      {
         for (const json::Object* object : file.data().objects("objects"))
         {
            if (object->get(kKind).is(name))
            {
               users.push_back(message(map, ": ", json::words(object->get("name"))));
            }
         }
      });
   }
   else
   {
      users = maps_where(world, [&](const json::Object& map) { return contains(tags(map), name); });
   }

   append(users, world_regions::users_of(data, tree_rules(key), name));
   append(users, battle_targets::users_of(world.file().path(), world.workspace().get(), key, name));
   return users;
}

void remove(World& world, const std::string& key, const std::string& name)
{
   json::Object& data = world.file().edit_data();
   size_t position = position_of(data.array_or_new(key), key, name);
   std::vector<std::string> users = users_of(world, key, name);

   if (!users.empty())
   {
      throw DocumentError(message(json::repr(name), " is used by ", join(users, ", ")));
   }

   guarded(data, [&] { data.edit_array(key)->remove_at(position); });
}

void rename(World& world, const std::string& key, const std::string& old_name, const std::string& given)
{
   std::string label = "Rename in " + key;
   std::string name = trimmed(given);

   EditGroup::run([&]
   {
      Document& file = world.file();

      file.edit(label, [&]
      {
         json::Object& data = file.edit_data();
         size_t position = position_of(data.array_or_new(key), key, old_name);

         if (name.empty() || (name != old_name && data.array(key)->contains(name)))
         {
            throw DocumentError(message(json::repr(name), " is empty or taken"));
         }

         guarded(data, [&]
         {
            data.edit_array(key)->edit(position) = name;
            world_regions::rename_in_rules(data, tree_rules(key), old_name, name);

            if (json::Value* rules = key == kMapKinds ? data.edit(kFades) : nullptr)
            {
               world_regions::rename_in_fades(*rules, old_name, name);
            }
         });
      });

      for_each_map(world, [&](const std::string&, Document& map)
      {
         map.edit(label, [&] { rename_uses(map.edit_data(), key, old_name, name); });
      });
   });
}

// -- a map ------------------------------------------------------------------------------------------------------------

int64_t darkness(const json::Object& map)
{
   return map.integer(kDarkness, 0);
}

std::vector<std::string> tags(const json::Object& map)
{
   return map.texts(kTags);
}

bool is_escape_point(const json::Object& map)
{
   const bool* flag = map.get(kEscape).flag();
   return flag != nullptr && *flag;
}

std::string kind(const json::Object& map)
{
   return map.text_or(kKind, "");
}

namespace
{

/// Sets a key of a map, or takes it away (null), and checks the map's rules.
void set(json::Object& map, const json::Object& world, const char* key, const json::Value& value)
{
   if (value.is_null())
   {
      map.remove(key);
   }
   else
   {
      map.set(key, value);
   }

   MapFieldRules::read(map, names(world, kMapTags), static_cast<int>(levels(world).size()), kWhere);
}

} // namespace

void set_darkness(json::Object& map, const json::Object& world, int64_t level)
{
   set(map, world, kDarkness, level != 0 ? json::Value(level) : json::Value());
}

void set_tags(json::Object& map, const json::Object& world, const std::vector<std::string>& tags)
{
   set(map, world, kTags, !tags.empty() ? json::Value(json::Array::of(tags)) : json::Value());
}

void set_escape_point(json::Object& map, const json::Object& world, bool is_one)
{
   set(map, world, kEscape, is_one ? json::Value(true) : json::Value());
}

void set_kind(json::Object& map, const json::Object& world, const std::string& kind)
{
   if (kind.empty())
   {
      map.remove(kKind);
   }
   else
   {
      map.set(kKind, kind);
   }

   MapFieldRules::check_kind(map, names(world, kMapKinds), kWhere);
}

// -- darkness levels --------------------------------------------------------------------------------------------------

namespace
{

json::Object level_entry(const DarknessLevel& level)
{
   return {{kLevelFields[0], level.lit}, {kLevelFields[1], level.brightness}};
}

/// The levels for editing: the engine's are written out when the world states none.
json::Array& live_levels(json::Object& world)
{
   if (world.array(kLevels) == nullptr)
   {
      json::Array written;

      for (const DarknessLevel& level : levels(world))
      {
         written.add(level_entry(level));
      }

      world.set(kLevels, written);
   }

   return *world.edit_array(kLevels);
}

} // namespace

std::vector<DarknessLevel> levels(const json::Object& world)
{
   return or_none([&] { return world_rules::darkness_levels(world); });
}

void add_level(json::Object& world, const DarknessLevel& level)
{
   live_levels(world);
   guarded(world, [&] { world.edit_array(kLevels)->add(level_entry(level)); });
}

void set_level(json::Object& world, int level, const std::string& field, int value)
{
   size_t count = live_levels(world).size();

   if (level < 1 || static_cast<size_t>(level) > count)
   {
      throw DocumentError(message("no darkness level ", level, " (1 to ", count, ")"));
   }

   guarded(world, [&]
   {
      if (json::Object* entry = world.edit_array(kLevels)->edit(static_cast<size_t>(level) - 1).edit_object())
      {
         entry->set(field, value);
      }
   });
}

void remove_level(World& world)
{
   json::Object& data = world.file().edit_data();
   size_t darkest = live_levels(data).size();

   if (darkest == 0)
   {
      throw DocumentError("the world has no darkness levels");
   }

   std::vector<std::string> users = maps_where(world, [&](const json::Object& map)
   {
      return darkness(map) >= static_cast<int64_t>(darkest);
   });

   if (!users.empty())
   {
      throw DocumentError(message("darkness level ", darkest, " is used by ", join(users, ", ")));
   }

   guarded(data, [&] { data.edit_array(kLevels)->remove_at(darkest - 1); });
}

// -- fade rules -------------------------------------------------------------------------------------------------------

namespace
{

/// A fade rule for changing it.
json::Object& fade_of(json::Object& world, int index)
{
   json::Array& rules = world.array_or_new(kFades);
   bool is_inside = index >= 0 && static_cast<size_t>(index) < rules.size();
   json::Object* rule = is_inside ? rules.edit(static_cast<size_t>(index)).edit_object() : nullptr;

   if (rule == nullptr)
   {
      throw DocumentError(message("no fade rule ", index + 1));
   }

   return *rule;
}

} // namespace

std::vector<const json::Object*> fades(const json::Object& world)
{
   return world.objects(kFades);
}

void add_fade(json::Object& world)
{
   if (world.array_or_new(kFades).size() >= static_cast<size_t>(FadeRule::kMaxRules))
   {
      throw DocumentError(message("a world has at most ", FadeRule::kMaxRules, " fade rules"));
   }

   json::Object rule;

   for (size_t color = kFadeSides; color < kFadeFields.size(); color++)
   {
      rule.set(kFadeFields[color], FadeRule::kColors.back());
   }

   guarded(world, [&] { world.edit_array(kFades)->add(rule); });
}

void set_fade(json::Object& world, int index, const std::string& key, const std::string& value)
{
   auto field = std::ranges::find(kFadeFields, key);

   if (field == kFadeFields.end())
   {
      throw DocumentError(message("a fade rule has no ", json::repr(key)));
   }

   bool is_side = static_cast<size_t>(field - kFadeFields.begin()) < kFadeSides;
   std::string standard = is_side ? kNoMatch : std::string(FadeRule::kColors.front());
   fade_of(world, index);

   guarded(world, [&]
   {
      json::Object& rule = fade_of(world, index);

      if (value.empty() || value == standard)
      {
         rule.remove(key);
      }
      else
      {
         rule.set(key, value);
      }
   });
}

void remove_fade(json::Object& world, int index)
{
   fade_of(world, index);
   guarded(world, [&] { world.edit_array(kFades)->remove_at(static_cast<size_t>(index)); });

   if (world.array(kFades)->empty())
   {
      world.remove(kFades);
   }
}

int move_fade(json::Object& world, int index, int step)
{
   fade_of(world, index);
   std::vector<json::Value>& rules = world.edit_array(kFades)->edit_all();
   int place = index + step;

   if (place < 0 || static_cast<size_t>(place) >= rules.size())
   {
      return index;
   }

   std::swap(rules[static_cast<size_t>(index)], rules[static_cast<size_t>(place)]);
   return place;
}

// -- flight points ----------------------------------------------------------------------------------------------------

namespace
{

/// Where a flight point is in the list, or -1.
int flight_index(const json::Array& points, const std::string& name)
{
   for (size_t i = 0; i < points.size(); i++)
   {
      if (points[i].object() != nullptr && points[i].object()->get("name").is(name))
      {
         return static_cast<int>(i);
      }
   }

   return -1;
}

size_t known_flight(json::Object& world, const std::string& name)
{
   int index = flight_index(world.array_or_new(kFlights), name);

   if (index < 0)
   {
      throw DocumentError(message("no flight point ", json::repr(name)));
   }

   return static_cast<size_t>(index);
}

void check(const json::Object& world)
{
   if (std::optional<std::string> found = problem(world))
   {
      throw DocumentError(*found);
   }
}

} // namespace

std::vector<FlightPoint> flights(const json::Object& world)
{
   return or_none([&] { return FlightPoint::read(world, map_names(world)); });
}

void add_flight(json::Object& world, const std::string& name, const std::string& map, Cell cell)
{
   json::Array& points = world.array_or_new(kFlights);

   if (flight_index(points, name) >= 0)
   {
      throw DocumentError(message("there is already a flight point ", json::repr(name)));
   }

   if (points.size() >= static_cast<size_t>(FlightPoint::kMaxPoints))
   {
      throw DocumentError(message("at most ", FlightPoint::kMaxPoints, " flight points"));
   }

   points.add(json::Object{{"name", name}, {"map", map}, {"x", cell.x}, {"y", cell.y}});
   check(world);
}

void set_flight(json::Object& world, const std::string& name, const std::string& field, const json::Value& value)
{
   if (!contains(kFlightFields, field))
   {
      throw DocumentError(message("a flight point's fields are ", join(kFlightFields, ", ")));
   }

   size_t index = known_flight(world, name);
   json::Object& point = *world.edit_array(kFlights)->edit(index).edit_object();
   bool is_same_label = field == "label" && (value.is_null() || value.is("") || value.is(name));
   bool is_default = is_same_label || (field == "facing" && value.is(kDefaultFacing));

   if (is_default)
   {
      point.remove(field);
   }
   else
   {
      point.set(field, value);
   }

   check(world);
}

void remove_flight(json::Object& world, const std::string& name)
{
   size_t index = known_flight(world, name);
   guarded(world, [&] { world.edit_array(kFlights)->remove_at(index); });
}

} // namespace jasper::field_edits
