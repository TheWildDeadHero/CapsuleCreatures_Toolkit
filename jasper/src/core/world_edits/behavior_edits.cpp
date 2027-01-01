/// @file
/// See behavior_edits.h.
#include "world_edits/behavior_edits.h"

#include <algorithm>

#include "compilers/movement_rules.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/mode_edits.h"
#include "worlds/direction.h"
#include "worlds/map_format.h"

namespace jasper::behavior_edits
{

namespace
{

constexpr const char* kWalls = "walls";
constexpr const char* kSolid = "solid";

json::Object& behavior_of(json::Object& world, const std::string& name)
{
   json::Array* all = world.edit_array(kKey);

   for (size_t i = 0; all != nullptr && i < all->size(); i++)
   {
      if ((*all)[i].object() != nullptr && (*all)[i].object()->get("name").is(name))
      {
         return *all->edit(i).edit_object();
      }
   }

   throw DocumentError(message("the world has no behavior ", json::repr(name)));
}

/// The entries of one list that are in another, in the first one's order.
std::vector<std::string> those_in(std::vector<std::string> from, const std::vector<std::string>& wanted)
{
   std::erase_if(from, [&](const std::string& name) { return !contains(wanted, name); });
   return from;
}

} // namespace

std::vector<Row> rows(const json::Object& world)
{
   std::vector<Row> made;
   const json::Array* all = world.array(kKey);

   for (size_t i = 0; all != nullptr && i < all->size(); i++)
   {
      json::Object behavior = (*all)[i].object() != nullptr ? *(*all)[i].object() : json::Object();
      auto kind = std::find_if(Behavior::kKinds.begin() + 1, Behavior::kKinds.end(), [&](std::string_view word)
      {
         return behavior.get(word).is_truthy();
      });

      Row row;
      row.name = json::words(behavior.get("name"));
      row.is_solid = behavior.get(kSolid) == json::Value(true);
      row.kind = kind != Behavior::kKinds.end() ? *kind : Behavior::kKinds.front();
      row.walls = behavior.texts(kWalls);

      if (behavior.array(mode_edits::kPassable) != nullptr)
      {
         row.passable = behavior.texts(mode_edits::kPassable);
      }

      if (Behavior::is_directed(row.kind))
      {
         row.direction = json::words(behavior.get(row.kind));
      }

      made.push_back(std::move(row));
   }

   return made;
}

std::vector<std::string> names(const json::Object& world)
{
   if (world.array(kKey) == nullptr)
   {
      return {std::string(kDefaultBehavior)};
   }

   std::vector<std::string> found;

   for (const json::Object* behavior : world.objects(kKey))
   {
      if (behavior->get("name").is_truthy())
      {
         found.push_back(json::words(behavior->get("name")));
      }
   }

   return found;
}

void add(json::Object& world, const std::string& name)
{
   std::vector<const json::Object*> known = world.objects(kKey);

   if (trimmed(name).empty())
   {
      throw DocumentError("a behavior needs a name");
   }

   if (std::ranges::any_of(known, [&](const json::Object* one) { return one->get("name").is(name); }))
   {
      throw DocumentError(message("the world already has a behavior ", json::repr(name)));
   }

   if (known.size() >= static_cast<size_t>(kMaxBehaviors))
   {
      throw DocumentError(message("a world has at most ", kMaxBehaviors, " behaviors"));
   }

   if (world.array(kKey) == nullptr)
   {
      // The engine's own list, written out.
      world.set(kKey, json::Array{json::Object{{"name", kDefaultBehavior}}});
   }

   world.edit_array(kKey)->add(json::Object{{"name", name}});
}

void set_kind(json::Object& world, const std::string& name, const std::string& kind, const std::string& direction)
{
   std::vector<std::string> kinds(Behavior::kKinds.begin(), Behavior::kKinds.end());

   if (!contains(kinds, kind))
   {
      throw DocumentError("a behavior's kind is one of " + join(kinds, ", "));
   }

   json::Object& behavior = behavior_of(world, name);
   std::for_each(kinds.begin() + 1, kinds.end(), [&](const std::string& word) { behavior.remove(word); });

   if (kind == kinds.front())
   {
      return;
   }

   if (!Behavior::is_directed(kind))
   {
      behavior.set(kind, true);
      return;
   }

   if (!direction::number(direction))
   {
      throw DocumentError(message("a ", kind, " needs a direction (", direction::kListed, ")"));
   }

   behavior.set(kind, direction);
}

void set_walls(json::Object& world, const std::string& name, const std::vector<std::string>& sides)
{
   bool are_directions =
      std::ranges::all_of(sides, [](const std::string& side) { return direction::number(side).has_value(); });

   if (!are_directions || distinct(sides).size() != sides.size())
   {
      throw DocumentError(message("walls list directions (", direction::kListed, "), each once"));
   }

   json::Object& behavior = behavior_of(world, name);

   if (sides.empty())
   {
      behavior.remove(kWalls);
   }
   else
   {
      // In the engine's order, as the compiler numbers them.
      behavior.set(kWalls, json::Array::of(those_in(direction::names(), sides)));
   }
}

void set_solid(json::Object& world, const std::string& name, bool is_solid)
{
   json::Object& behavior = behavior_of(world, name);

   if (is_solid)
   {
      behavior.set(kSolid, true);
   }
   else
   {
      behavior.remove(kSolid);
   }
}

void set_passable(json::Object& world, const std::string& name, const std::optional<std::vector<std::string>>& modes)
{
   std::vector<std::string> known = mode_edits::names(world);

   if (modes && !std::ranges::all_of(*modes, [&](const std::string& mode) { return contains(known, mode); }))
   {
      throw DocumentError(message("passable lists movement modes (", join(known, ", "), ")"));
   }

   json::Object& behavior = behavior_of(world, name);

   if (modes)
   {
      behavior.set(mode_edits::kPassable, json::Array::of(those_in(known, *modes)));
   }
   else
   {
      behavior.remove(mode_edits::kPassable);
   }
}

} // namespace jasper::behavior_edits
