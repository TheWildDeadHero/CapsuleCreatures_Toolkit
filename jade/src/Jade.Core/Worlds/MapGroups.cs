using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>A node of the world's map tree: a map, a group, or a level of the worlds tree, with its content.</summary>
/// <param name="name">The map's, group's or level's name.</param>
/// <param name="path">A group's path from the top, or null for a map or a level.</param>
/// <param name="children">What is in it; nothing for a map.</param>
/// <param name="level">A level's kind (<see cref="WorldRegions.kinds"/>), or null for a map or group.</param>
public sealed record MapNode(string name, IReadOnlyList<string>? path, IReadOnlyList<MapNode> children,
                             string? level = null)
{
   /// <summary>Whether the node is a group.</summary>
   public bool is_group => path is not null;

   /// <summary>Whether the node is a map.</summary>
   public bool is_map => path is null && level is null;

   /// <summary>What a list shows for the node.</summary>
   public string title => level is null ? name : $"{name} ({level})";

   /// <summary>The node of a map.</summary>
   public static MapNode of_map(string name) => new(name, null, []);
}

/// <summary>Where something is dropped on an entry of the tree of maps.</summary>
public enum DropPlace
{
   /// <summary>Before it.</summary>
   Before,

   /// <summary>Into it.</summary>
   Into,

   /// <summary>After it.</summary>
   After,
}

/// <summary>
/// The world's tree of map groups. A group is addressed by its path, the group names from the top; maps in no group
/// come last. Functions that change the world belong inside its document's edit().
/// </summary>
public static class MapGroups
{
   /// <summary>Deepest nesting the compiler takes.</summary>
   public const int MAX_DEPTH = 8;

   /// <summary>The world's key of the groups at the top.</summary>
   public const string KEY = "map_groups";

   /// <summary>The world's maps as a tree.</summary>
   public static List<MapNode> tree(JsonObject world, IReadOnlyList<string> map_names)
   {
      HashSet<string> listed = [];
      List<MapNode> nodes = nodes_of(world.array(KEY), [], map_names, listed);
      nodes.AddRange(map_names.Where(name => !listed.Contains(name)).Select(MapNode.of_map));
      return nodes;
   }

   /// <summary>Adds an empty group.</summary>
   public static void add(JsonObject world, IReadOnlyList<string> parent, string name)
   {
      if (parent.Count + 1 > MAX_DEPTH)
      {
         throw new DocumentError($"groups nest at most {MAX_DEPTH} deep");
      }

      JsonArray siblings = subgroups(world, parent);
      check_name(name, siblings.objects());
      siblings.Add(new JsonObject { ["name"] = name, ["maps"] = new JsonArray() });
   }

   /// <summary>Renames a group.</summary>
   public static void rename(JsonObject world, IReadOnlyList<string> path, string name)
   {
      JsonObject group = find(world, path);
      check_name(name, subgroups(world, parent_of(path)).objects().Where(other => other != group));
      group["name"] = name;
   }

   /// <summary>Removes a group; its maps and subgroups move up into its parent.</summary>
   public static void remove(JsonObject world, IReadOnlyList<string> path)
   {
      JsonObject group = find(world, path);
      JsonArray siblings = subgroups(world, parent_of(path));
      List<JsonObject> inside = group.array("groups")?.objects().ToList() ?? [];

      foreach (JsonObject moved in inside)
      {
         check_name(moved.text("name") ?? "", siblings.objects().Where(other => other != group));
      }

      int position = siblings.IndexOf(group);
      siblings.RemoveAt(position);
      siblings.InsertRange(position, inside);

      // The maps of a top-level group are simply no longer listed.
      if (path.Count > 1)
      {
         find(world, parent_of(path)).array_or_new("maps").AddRange(group.array("maps") ?? []);
      }

      if (world.array(KEY) is { Count: 0 })
      {
         world.Remove(KEY);
      }
   }

   /// <summary>Puts a map into a group, or takes it out of every group (an empty path).</summary>
   /// <param name="world">The world.</param>
   /// <param name="map_name">The map.</param>
   /// <param name="path">The group.</param>
   /// <param name="position">Its place among the group's maps, or null for the end.</param>
   public static void move_map(JsonObject world, string map_name, IReadOnlyList<string> path, int? position = null)
   {
      if (world.child("maps")?.ContainsKey(map_name) != true)
      {
         throw new DocumentError($"the world has no map {JsonText.repr(map_name)}");
      }

      JsonObject? target = path.Count > 0 ? find(world, path) : null;
      drop_map(world.array(KEY), map_name);

      if (target?.array_or_new("maps") is JsonArray maps)
      {
         maps.Insert(Math.Clamp(position ?? maps.Count, 0, maps.Count), map_name);
      }
   }

   /// <summary>Puts a group into another, or at the top level (an empty path).</summary>
   /// <param name="world">The world.</param>
   /// <param name="path">The group.</param>
   /// <param name="parent">Where it goes.</param>
   /// <param name="position">Its place among the groups there, or null for the end.</param>
   public static void move_group(JsonObject world, IReadOnlyList<string> path, IReadOnlyList<string> parent,
                                 int? position = null)
   {
      if (parent.Take(path.Count).SequenceEqual(path))
      {
         throw new DocumentError("a group cannot go inside itself");
      }

      JsonObject group = find(world, path);

      if (parent.Count + depth(group) > MAX_DEPTH)
      {
         throw new DocumentError($"groups nest at most {MAX_DEPTH} deep");
      }

      JsonArray siblings = subgroups(world, parent);
      check_name(group.text("name") ?? "", siblings.objects().Where(other => other != group));
      JsonArray old = subgroups(world, parent_of(path));
      int was = old.IndexOf(group);
      old.RemoveAt(was);
      int wanted = position ?? siblings.Count;

      // Taken out from before its new place, that moved one down.
      if (ReferenceEquals(old, siblings) && wanted > was && position is not null)
      {
         wanted--;
      }

      siblings.Insert(Math.Clamp(wanted, 0, siblings.Count), group);
   }

   /// <summary>Moves what was dragged to where it was dropped in the tree of maps.</summary>
   /// <param name="world">The world.</param>
   /// <param name="dragged">The map or group dragged.</param>
   /// <param name="target">The entry it was dropped on, or null for the empty space: the top level.</param>
   /// <param name="place">Where on the entry.</param>
   public static void drop(JsonObject world, MapNode dragged, MapNode? target, DropPlace place)
   {
      IReadOnlyList<string> parent = target is null ? []
                                   : !target.is_group ? group_of(world, target.name) ?? []
                                   : place == DropPlace.Into ? target.path! : parent_of(target.path!);
      bool is_beside = target is not null && target.is_group == dragged.is_group &&
         (!target.is_group || place != DropPlace.Into);
      int? position = null;

      if (is_beside && parent.Count + (dragged.is_group ? 1 : 0) > 0)
      {
         List<object?> siblings = dragged.is_group
            ? subgroups(world, parent).Select(group => (object?)(group as JsonObject)?.text("name")).ToList()
            : find(world,
                   parent).array("maps")?.Where(map => map is string name && name != dragged.name).ToList() ?? [];
         int beside = siblings.IndexOf(target!.name);
         position = beside < 0 ? null : place == DropPlace.After ? beside + 1 : beside;
      }

      if (!dragged.is_group)
      {
         move_map(world, dragged.name, parent, position);
      }
      else if (position is not null || !parent.SequenceEqual(parent_of(dragged.path!)))
      {
         move_group(world, dragged.path!, parent, position);
      }
   }

   private static int depth(JsonObject group)
   {
      return 1 + (group.array("groups")?.objects().Select(depth).DefaultIfEmpty(0).Max() ?? 0);
   }

   /// <summary>The group a map is in; null outside every group.</summary>
   public static IReadOnlyList<string>? group_of(JsonObject world, string map_name)
   {
      IReadOnlyList<string>? search(JsonArray? groups, IReadOnlyList<string> parent)
      {
         foreach (JsonObject group in groups?.objects() ?? [])
         {
            string[] path = [.. parent, group.text("name") ?? ""];

            if (group.array("maps")?.Contains(map_name) == true)
            {
               return path;
            }

            if (search(group.array("groups"), path) is { } found)
            {
               return found;
            }
         }

         return null;
      }

      return search(world.array(KEY), []);
   }

   /// <summary>Whether there is a group.</summary>
   public static bool exists(JsonObject world, IReadOnlyList<string> path)
   {
      JsonArray? level = world.array(KEY);

      foreach (string name in path)
      {
         JsonObject? found = level?.objects().FirstOrDefault(group => group.text("name") == name);

         if (found is null)
         {
            return false;
         }

         level = found.array("groups");
      }

      return true;
   }

   private static List<MapNode> nodes_of(JsonArray? groups, IReadOnlyList<string> parent,
                                         IReadOnlyList<string> map_names, HashSet<string> listed)
   {
      List<MapNode> nodes = [];

      foreach (JsonObject group in groups?.objects() ?? [])
      {
         string name = group.text("name") ?? "?";
         string[] path = [.. parent, name];
         List<MapNode> children = nodes_of(group.array("groups"), path, map_names, listed);

         // A map listed twice shows once.
         children.AddRange((group.array("maps")?.OfType<string>() ?? [])
                           .Where(map => map_names.Contains(map) && listed.Add(map))
                           .Select(MapNode.of_map));
         nodes.Add(new MapNode(name, path, children));
      }

      return nodes;
   }

   private static string[] parent_of(IReadOnlyList<string> path) => path.SkipLast(1).ToArray();

   private static JsonObject find(JsonObject world, IReadOnlyList<string> path)
   {
      JsonArray? level = world.array(KEY);
      JsonObject? found = null;

      foreach (string name in path)
      {
         found = level?.objects().FirstOrDefault(group => group.text("name") == name);
         level = found?.array("groups");
      }

      return found ?? throw new DocumentError($"no group {JsonText.repr(string.Join('/', path))}");
   }

   private static JsonArray subgroups(JsonObject world, IReadOnlyList<string> path)
   {
      return path.Count == 0 ? world.array_or_new(KEY) : find(world, path).array_or_new("groups");
   }

   private static void check_name(string name, IEnumerable<JsonObject> siblings)
   {
      if (name.Trim().Length == 0 || name.Contains('/'))
      {
         throw new DocumentError("a group needs a name without '/'");
      }

      if (siblings.Any(group => group.text("name") == name))
      {
         throw new DocumentError($"there is already a group {JsonText.repr(name)} here");
      }
   }

   private static void drop_map(JsonArray? groups, string map_name)
   {
      foreach (JsonObject group in groups?.objects() ?? [])
      {
         group.array("maps")?.Remove(map_name);
         drop_map(group.array("groups"), map_name);
      }
   }
}
