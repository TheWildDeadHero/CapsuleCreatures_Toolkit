using System.Text.Json;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>
/// The names of the world that the game's field actions (battle data) are used on: kinds of object and map tags. A
/// rename in the world reaches them when the world is saved, so the battle data on disk always names what the world
/// on disk does.
/// </summary>
public static class FieldActionTargets
{
   private const string SCHEMA = "capsule.structure/1";
   private const string STRUCTURE = "structure";
   private const string ACTIONS = "field_actions";
   private const string TARGET = "target";

   /// <summary>The kind of target each list of the world holds.</summary>
   private static readonly OrderedDictionary<string, string> kinds = new()
   {
      [MapField.OBJECT_KINDS] = "object", [MapField.MAP_TAGS] = "tag",
   };

   /// <summary>The field actions used on a name, as "field action NAME".</summary>
   /// <param name="world">The world.</param>
   /// <param name="key">The world's list the name is in.</param>
   /// <param name="name">The name.</param>
   public static List<string> users(World world, string key, string name)
   {
      return structure_of(world) is Document structure ? described(on(structure, kinds[key], name)) : [];
   }

   /// <summary>The names of a world that field actions can be used on, per list.</summary>
   internal static Dictionary<string, List<string>> names(JsonObject world)
   {
      return kinds.Keys.ToDictionary(key => key, key => world.array(key)?.OfType<string>().ToList() ?? []);
   }

   /// <summary>Makes the field actions follow what a save of the world renamed.</summary>
   /// <param name="world">The world.</param>
   /// <param name="before">What the file named before the save.</param>
   /// <param name="after">What it names now.</param>
   /// <returns>Each action changed and its new target.</returns>
   internal static List<string> follow(World world, Dictionary<string, List<string>> before,
                                       Dictionary<string, List<string>> after)
   {
      List<string> followed = [];

      foreach ((string key, string kind) in kinds)
      {
         List<string> old = before[key];
         List<string> now = after[key];

         // A name in the place of another is a rename; a list that grew or shrank was edited in other ways.
         foreach ((string from, string to) in old.Count == now.Count ? old.Zip(now) : [])
         {
            if (from != to && !now.Contains(from) && !old.Contains(to))
            {
               followed.AddRange(rename(world, kind, from, to).Select(place => $"{place}: {from} -> {to}"));
            }
         }
      }

      return followed;
   }

   private static List<string> rename(World world, string kind, string old, string name)
   {
      if (structure_of(world) is not Document structure || on(structure, kind, old) is not { Count: > 0 } actions)
      {
         return [];
      }

      List<string> found = described(actions);
      bool was_unsaved = structure.dirty;
      structure.edit("Follow the world's rename", () =>
         on(structure, kind, old).ForEach(a => a.child(TARGET)![kind] = name));

      // The Battle page's own unsaved changes are saved with it.
      if (!was_unsaved)
      {
         structure.save();
      }

      return found;
   }

   private static List<JsonObject> on(Document structure, string kind, string name)
   {
      return structure.data.array(ACTIONS)?.objects().Where(a =>
                                                            name.Equals(a.child(TARGET)?.get(kind))).ToList() ?? [];
   }

   private static List<string> described(List<JsonObject> actions)
   {
      return actions.Select(a => $"field action {Rules.text_of(a.get("name"))}").ToList();
   }

   /// <summary>The structure of the game's battle data, or null when there is none or it can't be read.</summary>
   private static Document? structure_of(World world)
   {
      try
      {
         return NearbyFiles.named(world.file.path, "battle") is string battle && File.Exists(battle) &&
                JsonText.load(battle).text(STRUCTURE) is { Length: > 0 } relative
            ? world.shared(PathText.real(Path.Combine(Path.GetDirectoryName(battle)!, relative)), SCHEMA)
            : null;
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException or DocumentError)
      {
         return null;
      }
   }
}
