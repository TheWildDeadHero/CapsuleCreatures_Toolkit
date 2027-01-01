using System.Text.RegularExpressions;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>A movement mode of the world.</summary>
/// <param name="index">Its number.</param>
/// <param name="name">Its name.</param>
/// <param name="walk">Its walking speed.</param>
/// <param name="run">Its running speed.</param>
/// <param name="can_run">Whether it runs.</param>
/// <param name="first_animation">Its first animation of the walker's sprite.</param>
/// <param name="passable">The behaviors it enters, or null for all that let it.</param>
/// <param name="enters">The behaviors it enters in the end.</param>
/// <param name="dismount">Whether leaving its cells ends it.</param>
/// <param name="turn_frames">Frames a turn takes.</param>
/// <param name="bumps">Whether it bumps into walls.</param>
/// <param name="keeps_moving">Whether it keeps going.</param>
public sealed record ModeRow(int index, string name, object? walk, object? run, object? can_run,
                             object? first_animation, IReadOnlyList<string>? passable, IReadOnlyList<string> enters,
                             bool dismount, object? turn_frames, bool bumps, bool keeps_moving);

/// <summary>The world's movement modes: on foot, and what the player rides.</summary>
public static partial class MovementModes
{
   private const string KEY = "vehicle_classes";
   private const string PASSABLE = "passable";
   private const string SPEEDS = "speeds";
   private const long DEFAULT_WALK = 1;
   private const long DEFAULT_RUN = 2;

   private static readonly string[] fields =
   [
      "walk", "run", "can_run", "first_animation", PASSABLE, "dismount", "turn_frames", "bumps", "keeps_moving",
   ];

   private static readonly (string key, string what, string field)[] followers =
   [
      ("behaviors", "behavior", PASSABLE), ("encounter_methods", "encounter method", "vehicles"),
   ];

   /// <summary>The modes' names, on foot first.</summary>
   public static List<string> names(JsonObject world)
   {
      return WorldSettings.vehicle_names(world).Select(name => name as string ?? JsonText.repr(name)).ToList();
   }

   /// <summary>The modes, in order.</summary>
   public static List<ModeRow> rows(JsonObject world)
   {
      List<string> all = names(world);
      JsonArray raw = world.get(KEY, new JsonArray([WorldSettings.vehicle_names([])[0]])) as JsonArray ?? [];
      List<JsonObject> behaviors = world.array("behaviors")?.objects().ToList() ?? [];
      return raw.Select((entry, i) =>
      {
         JsonObject mode = entry as JsonObject ?? (entry is string text ? new JsonObject { ["name"] = text } : []);
         JsonObject speeds = mode.child(SPEEDS) ?? [];
         JsonArray? passable = mode.array(PASSABLE);
         IEnumerable<string> enters = behaviors
            .Where(b => !Rules.is_set(b.get("solid")) && b.array(PASSABLE)?.Contains(all[i]) != false &&
                        passable?.Contains(b.get("name")) != false).Select(b => b.text("name") ?? "");
         return new ModeRow(i, mode.text("name") ?? "", speeds.get("walk", DEFAULT_WALK),
                            speeds.get("run", DEFAULT_RUN),
                            mode.get("can_run", true), mode.get("first_animation", 0L),
                            passable?.Select(Rules.text_of).ToList(), enters.ToList(), mode.get("dismount") is true,
                            mode.get("turn_frames", 0L), mode.get("bumps") is true, mode.get("keeps_moving") is true);
      }).ToList();
   }

   /// <summary>Adds a mode.</summary>
   public static void add(JsonObject world, string name)
   {
      name = check_name(world, name);

      if (names(world).Count >= WorldSettings.MAX_VEHICLE_CLASSES)
      {
         throw new DocumentError($"at most {WorldSettings.MAX_VEHICLE_CLASSES} movement modes (the engine's limit)");
      }

      Edits.guarded(() => ElevationLevels.problem(world), () => own(world).Add(name));
   }

   /// <summary>Renames a mode, also in the behaviors and encounter methods that name it.</summary>
   /// <returns>What followed.</returns>
   public static List<string> rename(JsonObject world, string old, string name)
   {
      name = check_name(world, name);
      List<string> followed = [];
      Edits.guarded(() => ElevationLevels.problem(world), () =>
      {
         JsonArray modes = own(world);
         int index = names(world).IndexOf(old);

         if (index < 0)
         {
            throw new DocumentError($"no movement mode {JsonText.repr(old)}");
         }

         if (modes[index] is JsonObject mode)
         {
            mode["name"] = name;
         }
         else
         {
            modes[index] = name;
         }

         followed = follow(world, old, name);
      });
      return followed;
   }

   /// <summary>Removes a mode, also from the behaviors and encounter methods that name it.</summary>
   /// <returns>What followed.</returns>
   public static List<string> remove(JsonObject world, string name)
   {
      int index = find(world, name);

      if (index == 0)
      {
         throw new DocumentError("class 0 is on foot: rename it instead");
      }

      List<string> followed = [];
      Edits.guarded(() => ElevationLevels.problem(world), () =>
      {
         own(world).RemoveAt(index);
         followed = follow(world, name, null);
      });
      return followed;
   }

   /// <summary>Moves a mode up or down; on foot stays first.</summary>
   public static bool move(JsonObject world, string name, int by)
   {
      int index = find(world, name);
      int to = index + by;

      if (index == 0 || to <= 0 || to >= names(world).Count)
      {
         return false;
      }

      JsonArray modes = own(world);
      object? mode = modes[index];
      modes.RemoveAt(index);
      modes.Insert(to, mode);
      return true;
   }

   /// <summary>Sets a field of a mode; null leaves it out.</summary>
   public static void set(JsonObject world, string name, string key, object? value)
   {
      if (!fields.Contains(key))
      {
         throw new DocumentError($"a movement mode's fields are {string.Join(", ", fields)}");
      }

      if (key == PASSABLE && value is not null)
      {
         List<object?> known = world.array("behaviors")?.objects().Select(b => b.get("name")).ToList() ?? [];
         JsonArray unknown = value is JsonArray listed ? new JsonArray(listed.Where(b => !known.Contains(b))) : [value];

         if (unknown.Count > 0)
         {
            throw new DocumentError(
               $"passable lists behaviors ({string.Join(", ", known.Select(k => k as string ?? JsonText.repr(k)))}), " +
               $"got {JsonText.repr(unknown)}");
         }
      }

      Edits.guarded(() => ElevationLevels.problem(world), () =>
      {
         JsonArray modes = own(world);
         List<string> all = names(world);
         int index = all.IndexOf(name);

         if (index < 0)
         {
            throw new DocumentError($"no movement mode {JsonText.repr(name)} ({string.Join(", ", all)})");
         }

         if (modes[index] is not JsonObject mode)
         {
            modes[index] = mode = new JsonObject { ["name"] = modes[index] };
         }

         JsonObject holder = key is "walk" or "run" ? mode.child_or_new(SPEEDS) : mode;

         if (value is null)
         {
            holder.Remove(key);
         }
         else
         {
            holder[key] = JsonValues.copy(value);
         }

         if (mode.child(SPEEDS) is { Count: 0 })
         {
            mode.Remove(SPEEDS);
         }
      });
   }

   /// <summary>Where the game's scripts change to a mode ("scripts: FILE line N").</summary>
   public static List<string> users(string world_path, string name)
   {
      List<string> found = [];

      foreach (ScriptSource source in ScriptSource.of(NearbyFiles.named(world_path, "scripts")))
      {
         found.AddRange(vehicle_statement().Matches(source.text).Where(m => m.Groups[1].Value == name)
                                           .Select(m => $"scripts: {source.name} line {source.line_of(m.Index)}"));
      }

      return found;
   }

   private static List<string> follow(JsonObject world, string old, string? name)
   {
      List<string> followed = [];

      foreach ((string key, string what, string field) in followers)
      {
         foreach (JsonObject entry in world.array(key)?.objects() ?? [])
         {
            if (entry.array(field) is JsonArray listed && listed.Contains(old))
            {
               entry[field] = new JsonArray(listed.Where(v => name is not null || !Equals(v, old))
                                                  .Select(v => Equals(v, old) ? name : v));
               followed.Add($"{what} {Rules.text_of(entry.get("name"))}");
            }
         }
      }

      return followed;
   }

   private static int find(JsonObject world, string name)
   {
      int index = names(world).IndexOf(name);
      return index >= 0 ? index : throw new DocumentError($"no movement mode {JsonText.repr(name)}");
   }

   private static JsonArray own(JsonObject world)
   {
      if (world.array(KEY) is not JsonArray listed)
      {
         world[KEY] = listed = new JsonArray(WorldSettings.vehicle_names([]));
      }

      return listed;
   }

   private static string check_name(JsonObject world, string name)
   {
      name = name.Trim();

      if (name.Length == 0)
      {
         throw new DocumentError("movement mode names can't be empty");
      }

      return names(world).Contains(name)
         ? throw new DocumentError($"there is already a movement mode {JsonText.repr(name)}")
         : name;
   }

   [GeneratedRegex(@"\bvehicle\s+([A-Za-z_][A-Za-z0-9_]*)\s*;")]
   private static partial Regex vehicle_statement();
}
