using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>A node of the world's map tree: a map, or a group with its content.</summary>
/// <param name="name">The map's or group's name.</param>
/// <param name="path">A group's path from the top, or null for a map.</param>
/// <param name="children">A group's subgroups and maps.</param>
public sealed record MapNode(string name, IReadOnlyList<string>? path, IReadOnlyList<MapNode> children)
{
   /// <summary>Whether the node is a group.</summary>
   public bool is_group => path is not null;
}

/// <summary>
/// The world's tree of map groups. A group is addressed by its path, the group names from the top; maps in no group
/// come last. Functions that change the world belong inside its document's edit().
/// </summary>
public static class MapGroups
{
   /// <summary>Deepest nesting the compiler takes.</summary>
   public const int MAX_DEPTH = 8;

   private const string TOP_KEY = "map_groups";

   /// <summary>The world's maps as a tree.</summary>
   public static List<MapNode> tree(JsonObject world, IReadOnlyList<string> map_names)
   {
      HashSet<string> listed = [];
      List<MapNode> nodes = nodes_of(world.array(TOP_KEY), [], map_names, listed);
      nodes.AddRange(map_names.Where(name => !listed.Contains(name)).Select(map_node));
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

      if (world.array(TOP_KEY) is { Count: 0 })
      {
         world.Remove(TOP_KEY);
      }
   }

   /// <summary>Puts a map at the end of a group, or takes it out of every group (an empty path).</summary>
   public static void move_map(JsonObject world, string map_name, IReadOnlyList<string> path)
   {
      if (world.child("maps")?.ContainsKey(map_name) != true)
      {
         throw new DocumentError($"the world has no map {JsonText.repr(map_name)}");
      }

      JsonObject? target = path.Count > 0 ? find(world, path) : null;
      drop_map(world.array(TOP_KEY), map_name);
      target?.array_or_new("maps").Add(map_name);
   }

   private static MapNode map_node(string name) => new(name, null, []);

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
                           .Select(map_node));
         nodes.Add(new MapNode(name, path, children));
      }

      return nodes;
   }

   private static string[] parent_of(IReadOnlyList<string> path) => path.SkipLast(1).ToArray();

   private static JsonObject find(JsonObject world, IReadOnlyList<string> path)
   {
      JsonArray? level = world.array(TOP_KEY);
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
      return path.Count == 0 ? world.array_or_new(TOP_KEY) : find(world, path).array_or_new("groups");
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
