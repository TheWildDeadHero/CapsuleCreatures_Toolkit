/// @file
/// See map_groups.h.
#include "worlds/map_groups.h"

#include <algorithm>
#include <set>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::map_groups
{

namespace
{

constexpr std::string_view kTopKey = "map_groups";

std::vector<MapNode> nodes_of(const json::Array* groups, const GroupPath& parent,
                              const std::vector<std::string>& map_names, std::set<std::string>& listed)
{
   std::vector<MapNode> nodes;

   for (const json::Object* group : groups != nullptr ? groups->objects() : std::vector<const json::Object*>())
   {
      std::string name = group->text_or("name", "?");
      GroupPath path = parent;
      path.push_back(name);
      std::vector<MapNode> children = nodes_of(group->array("groups"), path, map_names, listed);
      const json::Array* maps = group->array("maps");

      for (const std::string& map : maps != nullptr ? maps->texts() : std::vector<std::string>())
      {
         // A map listed twice shows once.
         if (contains(map_names, map) && listed.insert(map).second)
         {
            children.push_back({map, std::nullopt, {}});
         }
      }

      nodes.push_back({name, path, std::move(children)});
   }

   return nodes;
}

/// Where a group is in a list, or -1.
int position_of(const json::Array* groups, const std::string& name)
{
   for (size_t i = 0; groups != nullptr && i < groups->size(); i++)
   {
      const json::Object* group = (*groups)[i].object();

      if (group != nullptr && group->get("name").is(name))
      {
         return static_cast<int>(i);
      }
   }

   return -1;
}

GroupPath parent_of(const GroupPath& path)
{
   return {path.begin(), path.end() - 1};
}

/// A group, for changing it.
json::Object& find(json::Object& world, const GroupPath& path)
{
   json::Array* level = world.edit_array(kTopKey);
   json::Object* found = nullptr;

   for (const std::string& name : path)
   {
      int position = position_of(level, name);

      if (position < 0)
      {
         throw DocumentError(message("no group ", json::repr(join(path, "/"))));
      }

      found = level->edit(static_cast<size_t>(position)).edit_object();
      level = found->edit_array("groups");
   }

   return *found;
}

/// The groups inside one, for changing them (an empty path: the top ones).
json::Array& subgroups(json::Object& world, const GroupPath& path)
{
   return path.empty() ? world.array_or_new(kTopKey) : find(world, path).array_or_new("groups");
}

/// Refuses a name no group can have, or one that a sibling has.
/// @param own  the position of the group that gets the name (it may keep its own), or -1
void check_name(const std::string& name, const json::Array& siblings, int own = -1)
{
   if (trimmed(name).empty() || name.find('/') != std::string::npos)
   {
      throw DocumentError("a group needs a name without '/'");
   }

   for (size_t i = 0; i < siblings.size(); i++)
   {
      const json::Object* group = siblings[i].object();

      if (static_cast<int>(i) != own && group != nullptr && group->get("name").is(name))
      {
         throw DocumentError(message("there is already a group ", json::repr(name), " here"));
      }
   }
}

void drop_map(json::Array* groups, const std::string& map_name)
{
   for (size_t i = 0; groups != nullptr && i < groups->size(); i++)
   {
      json::Object* group = groups->edit(i).edit_object();

      if (group == nullptr)
      {
         continue;
      }

      json::Array* maps = group->edit_array("maps");
      int position = maps != nullptr ? maps->index_of(map_name) : -1;

      if (position >= 0)
      {
         maps->remove_at(static_cast<size_t>(position));
      }

      drop_map(group->edit_array("groups"), map_name);
   }
}

std::optional<GroupPath> group_in(const json::Object& level, std::string_view key, const std::string& map_name)
{
   for (const json::Object* group : level.objects(key))
   {
      GroupPath path = {group->text_or("name", "?")};
      const json::Array* maps = group->array("maps");

      if (maps != nullptr && maps->contains(map_name))
      {
         return path;
      }

      if (std::optional<GroupPath> below = group_in(*group, "groups", map_name))
      {
         path.insert(path.end(), below->begin(), below->end());
         return path;
      }
   }

   return std::nullopt;
}

} // namespace

std::optional<GroupPath> group_of(const json::Object& world, const std::string& map_name)
{
   return group_in(world, kTopKey, map_name);
}

bool is_group(const json::Object& world, const GroupPath& path)
{
   const json::Array* level = world.array(kTopKey);

   for (const std::string& name : path)
   {
      int position = position_of(level, name);

      if (position < 0)
      {
         return false;
      }

      level = (*level)[static_cast<size_t>(position)].object()->array("groups");
   }

   return true;
}

std::vector<MapNode> tree(const json::Object& world, const std::vector<std::string>& map_names)
{
   std::set<std::string> listed;
   std::vector<MapNode> nodes = nodes_of(world.array(kTopKey), {}, map_names, listed);

   for (const std::string& map : map_names)
   {
      if (!listed.contains(map))
      {
         nodes.push_back({map, std::nullopt, {}});
      }
   }

   return nodes;
}

void add(json::Object& world, const GroupPath& parent, const std::string& name)
{
   if (parent.size() + 1 > kMaxDepth)
   {
      throw DocumentError(message("groups nest at most ", kMaxDepth, " deep"));
   }

   json::Array& siblings = subgroups(world, parent);
   check_name(name, siblings);
   siblings.add(json::Object{{"name", name}, {"maps", json::Array()}});
}

void rename(json::Object& world, const GroupPath& path, const std::string& name)
{
   find(world, path);
   json::Array& siblings = subgroups(world, parent_of(path));
   check_name(name, siblings, position_of(&siblings, path.back()));
   find(world, path).set("name", name);
}

void remove(json::Object& world, const GroupPath& path)
{
   json::Object group = find(world, path);
   json::Array& siblings = subgroups(world, parent_of(path));
   int position = position_of(&siblings, path.back());
   std::vector<json::Value> inside;

   if (const json::Array* groups = group.array("groups"))
   {
      std::copy_if(groups->begin(), groups->end(), std::back_inserter(inside),
                   [](const json::Value& value) { return value.object() != nullptr; });
   }

   for (const json::Value& moved : inside)
   {
      check_name(moved.object()->text_or("name", ""), siblings, position);
   }

   std::vector<json::Value>& all = siblings.edit_all();
   auto at = all.erase(all.begin() + position);
   all.insert(at, inside.begin(), inside.end());

   // The maps of a top-level group are simply no longer listed.
   const json::Array* maps = group.array("maps");

   if (path.size() > 1 && maps != nullptr)
   {
      std::vector<json::Value>& target = find(world, parent_of(path)).array_or_new("maps").edit_all();
      target.insert(target.end(), maps->begin(), maps->end());
   }

   const json::Array* top = world.array(kTopKey);

   if (top != nullptr && top->empty())
   {
      world.remove(kTopKey);
   }
}

void move_map(json::Object& world, const std::string& map_name, const GroupPath& path)
{
   const json::Object* maps = world.child("maps");

   if (maps == nullptr || !maps->contains(map_name))
   {
      throw DocumentError(message("the world has no map ", json::repr(map_name)));
   }

   if (!path.empty())
   {
      find(world, path);
   }

   drop_map(world.edit_array(kTopKey), map_name);

   if (!path.empty())
   {
      find(world, path).array_or_new("maps").add(map_name);
   }
}

} // namespace jasper::map_groups
