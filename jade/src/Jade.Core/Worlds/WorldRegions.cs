using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>
/// The world's worlds tree: worlds, their regions, and their subregions, which hold the maps. A level is addressed by
/// its kind and its name, which is unique in its kind. In a world with a tree every map is in exactly one subregion,
/// and the edits here keep that true. Functions that change the world belong inside its document's edit().
/// </summary>
public static class WorldRegions
{
   /// <summary>The kind of the levels at the top.</summary>
   public const string WORLD = "world";

   /// <summary>The kind of a world's levels.</summary>
   public const string REGION = "region";

   /// <summary>The kind of the levels that hold maps.</summary>
   public const string SUBREGION = "subregion";

   private const string NAME = "name";
   private const string MAPS = "maps";

   /// <summary>The kinds of level, from the top down.</summary>
   public static IReadOnlyList<string> kinds { get; } = [WORLD, REGION, SUBREGION];

   // -- reading ---------------------------------------------------------------------------------------------------

   /// <summary>Whether the world has a worlds tree.</summary>
   public static bool has_tree(JsonObject world) => world.array(WorldTree.KEY) is { Count: > 0 };

   /// <summary>The kind above a kind, or null at the top.</summary>
   public static string? kind_above(string kind) => kinds.position(kind) is > 0 and int at ? kinds[at - 1] : null;

   /// <summary>The key of the list a level keeps what is in it under.</summary>
   public static string inside_key(string kind)
   {
      return kind switch
      {
         WORLD => "regions",
         REGION => "subregions",
         _ => MAPS,
      };
   }

   /// <summary>Every level of a kind with the level above it (null for a world), in the tree's order.</summary>
   public static List<(JsonObject level, JsonObject? parent)> levels(JsonObject world, string kind)
   {
      if (kind_above(kind) is not string above)
      {
         return (world.array(WorldTree.KEY)?.objects() ?? []).Select(top => (top, (JsonObject?)null)).ToList();
      }

      return levels(world, above).SelectMany(
         found => (found.level.array(inside_key(above))?.objects() ?? []).Select(
            level => (level, (JsonObject?)found.level))).ToList();
   }

   /// <summary>A level, or null.</summary>
   public static JsonObject? find(JsonObject world, string kind, string? name)
   {
      return levels(world, kind).Find(found => found.level.text(NAME) == name).level;
   }

   /// <summary>The level above a level, or null.</summary>
   public static JsonObject? parent_of(JsonObject world, string kind, string? name)
   {
      return levels(world, kind).Find(found => found.level.text(NAME) == name).parent;
   }

   /// <summary>The name of the subregion a map is in, or null.</summary>
   public static string? subregion_of(JsonObject world, string map_name) => place_of(world, map_name).subregion;

   /// <summary>The names of a map's world, region and subregion; null where it is in none.</summary>
   public static (string? world, string? region, string? subregion) place_of(JsonObject world, string map_name)
   {
      (JsonObject level, JsonObject? parent) = levels(world, SUBREGION).Find(found => holds(found.level, map_name));
      string? region = parent?.text(NAME);
      return level is null ? (null, null, null)
                           : (parent_of(world, REGION, region)?.text(NAME), region, level.text(NAME));
   }

   /// <summary>The world's maps for a list of maps: by its worlds tree if it has one, else by its map groups.</summary>
   public static List<MapNode> map_list(JsonObject world, IReadOnlyList<string> map_names)
   {
      if (!has_tree(world))
      {
         return MapGroups.tree(world, map_names);
      }

      HashSet<string> listed = [];
      List<MapNode> nodes = levels(world, WORLD).Select(top => node_of(top.level, WORLD, map_names, listed)).ToList();
      nodes.AddRange(map_names.Where(name => !listed.Contains(name)).Select(MapNode.of_map));
      return nodes;
   }

   private static MapNode node_of(JsonObject level, string kind, IReadOnlyList<string> map_names,
                                  HashSet<string> listed)
   {
      JsonArray inside = level.array(inside_key(kind)) ?? [];
      List<MapNode> children = kind == SUBREGION
         ? inside.OfType<string>().Where(name => map_names.Contains(name) && listed.Add(name)).Select(MapNode.of_map)
                 .ToList()
         : inside.objects().Select(child => node_of(child, kind_below(kind), map_names, listed)).ToList();
      return new MapNode(level.text(NAME) ?? "?", null, children, kind);
   }

   private static string kind_below(string kind) => kinds[kinds.position(kind) + 1];

   private static bool holds(JsonObject subregion, string map_name)
   {
      return subregion.array(MAPS)?.Contains(map_name) == true;
   }

   // -- levels ----------------------------------------------------------------------------------------------------

   /// <summary>Adds an empty level.</summary>
   /// <param name="world">The world.</param>
   /// <param name="kind">The level's kind.</param>
   /// <param name="name">Its name.</param>
   /// <param name="parent">The level it goes into; null for a world.</param>
   public static void add_level(JsonObject world, string kind, string name, string? parent = null)
   {
      check_name(world, kind, name, null);
      JsonArray siblings;

      if (kind_above(kind) is string above)
      {
         JsonObject target = find(world, above, parent ?? "") ?? throw new DocumentError(
            $"no {above} {JsonText.repr(parent)} to put the {kind} in");
         siblings = target.array_or_new(inside_key(above));
      }
      else
      {
         siblings = world.array_or_new(WorldTree.KEY);
      }

      siblings.Add(new JsonObject { [NAME] = name });
   }

   /// <summary>Renames a level.</summary>
   public static void rename_level(JsonObject world, string kind, string name, string new_name)
   {
      JsonObject level = level_of(world, kind, name);
      check_name(world, kind, new_name, level);
      level[NAME] = new_name;
   }

   /// <summary>
   /// Removes a level that holds no map: a map is always in a subregion, so it has to be moved out first. The last
   /// world takes the tree with it.
   /// </summary>
   public static void remove_level(JsonObject world, string kind, string name)
   {
      JsonObject level = level_of(world, kind, name);
      List<string> held = maps_under(level, kind);

      if (held.Count > 0)
      {
         throw new DocumentError($"{kind} {JsonText.repr(name)} still holds {string.Join(", ", held)}: move them to " +
                                 "another subregion first");
      }

      JsonArray siblings = kind == WORLD
         ? world.array(WorldTree.KEY)!
         : parent_of(world, kind, name)!.array(inside_key(kind_above(kind)!))!;
      siblings.RemoveAt(siblings.FindIndex(other => ReferenceEquals(other, level)));

      if (!has_tree(world))
      {
         world.Remove(WorldTree.KEY);
      }
   }

   /// <summary>A level that must be there.</summary>
   internal static JsonObject level_of(JsonObject world, string kind, string name)
   {
      return find(world, kind, name) ?? throw new DocumentError($"no {kind} {JsonText.repr(name)}");
   }

   private static List<string> maps_under(JsonObject level, string kind)
   {
      JsonArray inside = level.array(inside_key(kind)) ?? [];
      return kind == SUBREGION
         ? inside.OfType<string>().ToList()
         : inside.objects().SelectMany(child => maps_under(child, kind_below(kind))).ToList();
   }

   private static void check_name(JsonObject world, string kind, string name, JsonObject? renamed)
   {
      if (!Rules.is_plain_name(name))
      {
         throw new DocumentError($"a {kind} name is letters, digits and underscores, starting with a letter: " +
                                 JsonText.repr(name));
      }

      if (levels(world, kind).Any(found => found.level != renamed && found.level.text(NAME) == name))
      {
         throw new DocumentError($"there is already a {kind} named {JsonText.repr(name)}");
      }
   }

   // -- maps ------------------------------------------------------------------------------------------------------

   /// <summary>Puts a map into a subregion, out of the one it was in.</summary>
   /// <param name="world">The world.</param>
   /// <param name="map_name">The map.</param>
   /// <param name="subregion">The subregion.</param>
   /// <param name="position">Its place among the subregion's maps, or null for the end.</param>
   public static void move_map(JsonObject world, string map_name, string subregion, int? position = null)
   {
      if (world.child(MAPS)?.ContainsKey(map_name) != true)
      {
         throw new DocumentError($"the world has no map {JsonText.repr(map_name)}");
      }

      JsonObject target = level_of(world, SUBREGION, subregion);

      foreach ((JsonObject other, _) in levels(world, SUBREGION))
      {
         other.array(MAPS)?.Remove(map_name);
      }

      JsonArray maps = target.array_or_new(MAPS);
      maps.Insert(Math.Clamp(position ?? maps.Count, 0, maps.Count), map_name);
   }

   /// <summary>
   /// Moves what was dragged to where it was dropped in the list of maps. In a world with a tree a map goes into the
   /// subregion it is dropped on, or next to the map it is dropped beside; its levels stay, and any other place
   /// changes nothing. Without a tree the map groups change.
   /// </summary>
   /// <param name="world">The world.</param>
   /// <param name="dragged">The entry dragged.</param>
   /// <param name="target">The entry it was dropped on, or null for the empty space.</param>
   /// <param name="place">Where on the entry.</param>
   public static void drop(JsonObject world, MapNode dragged, MapNode? target, DropPlace place)
   {
      if (!has_tree(world))
      {
         MapGroups.drop(world, dragged, target, place);
      }
      else if (dragged.is_map && target is { level: SUBREGION })
      {
         move_map(world, dragged.name, target.name);
      }
      else if (dragged.is_map && target is { is_map: true } && target.name != dragged.name &&
               subregion_of(world, target.name) is string subregion)
      {
         List<object?> others = find(world, SUBREGION, subregion)!.array(MAPS)!
            .Where(map => map as string != dragged.name).ToList();
         move_map(world, dragged.name, subregion, others.IndexOf(target.name) + (place == DropPlace.After ? 1 : 0));
      }
   }

   /// <summary>
   /// Puts a new map into a subregion: the one given, else that of the world's start map, else the first one. A world
   /// without a tree stays as it is.
   /// </summary>
   public static void place_new_map(JsonObject world, string map_name, string? subregion = null)
   {
      if (subregion is null)
      {
         subregion = world.child("start")?.text("map") is string start ? subregion_of(world, start) : null;
         subregion ??= levels(world, SUBREGION).FirstOrDefault().level?.text(NAME);
      }

      if (subregion is not null)
      {
         move_map(world, map_name, subregion);
      }
   }
}
