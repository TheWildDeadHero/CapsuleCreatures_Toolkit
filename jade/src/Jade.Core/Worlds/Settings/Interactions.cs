using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>
/// The scripts that run when the player looks at a cell no object or sign answers for, by the cell's behavior.
/// </summary>
public static class Interactions
{
   private const string KEY = "interactions";
   private static readonly string[] conditions = ["facing", "vehicle", "flag"];
   private static readonly string[] switches = ["same_level", "after_actions"];

   /// <summary>A rule's keys.</summary>
   public static IReadOnlyList<string> keys { get; } = ["behavior", "script", .. conditions, .. switches];

   /// <summary>The rules, in the order they are tried.</summary>
   public static List<JsonObject> rules(JsonObject world) => world.array(KEY)?.objects().ToList() ?? [];

   /// <summary>The names of the world's behaviors.</summary>
   public static List<string> behavior_names(JsonObject world)
   {
      return world.array("behaviors")?.objects().Where(b => Rules.is_set(b.get("name")))
                                                .Select(b => Rules.text_of(b.get("name"))).ToList() ??
             [MapFormat.DEFAULT_BEHAVIOR];
   }

   /// <summary>Adds a rule.</summary>
   /// <param name="world">The world.</param>
   /// <param name="rule">The rule.</param>
   /// <param name="index">Its place, or null for the last.</param>
   /// <returns>Its place.</returns>
   public static int add(JsonObject world, JsonObject rule, int? index = null)
   {
      JsonArray raw = copy(world);
      int at = Math.Clamp(index ?? raw.Count, 0, raw.Count);
      raw.Insert(at, clean(rule));
      store(world, raw);
      return at;
   }

   /// <summary>Changes keys of a rule; null leaves one out.</summary>
   public static void set(JsonObject world, int index, JsonObject changes)
   {
      JsonArray raw = copy(world);
      check_index(raw, index);
      List<string> unknown = changes.Keys.Except(keys).Order(Text.PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError(
            $"a rule has no {string.Join(", ", unknown)} (its keys: {string.Join(", ", keys)})");
      }

      JsonObject rule = JsonValues.copy_object(raw[index] as JsonObject ?? []);

      foreach ((string key, object? value) in changes)
      {
         rule[key] = value;
      }

      raw[index] = clean(rule);
      store(world, raw);
   }

   /// <summary>Removes a rule.</summary>
   public static void remove(JsonObject world, int index)
   {
      JsonArray raw = copy(world);
      check_index(raw, index);
      raw.RemoveAt(index);
      store(world, raw);
   }

   /// <summary>Moves a rule up or down.</summary>
   /// <returns>Its new place.</returns>
   public static int move(JsonObject world, int index, int by)
   {
      JsonArray raw = copy(world);
      check_index(raw, index);
      int to = Math.Clamp(index + by, 0, raw.Count - 1);
      object? rule = raw[index];
      raw.RemoveAt(index);
      raw.Insert(to, rule);
      store(world, raw);
      return to;
   }

   /// <summary>What is wrong with the rules, or worth a look ("error: ..." and "warning: ...").</summary>
   public static List<string> problems(World world)
   {
      List<string> found = [];
      List<JsonObject> raw = rules(world.file.data);

      if (raw.Count == 0)
      {
         return found;
      }

      Compiled<ScriptNames> names = world.names();
      bool has_scripts = world.scripts_path is not null;

      if (has_scripts && names.error is string unread)
      {
         found.Add($"warning: scripts and flags not checked: {unread}");
      }

      ScriptNames known = names.value ?? (has_scripts ? ScriptNames.any : ScriptNames.none);

      if (Edits.problem(() => compile(world.file.data, new JsonArray(raw), known)) is string error)
      {
         found.Add($"error: {error}");
         return found;
      }

      foreach ((int i, JsonObject rule) in raw.Index())
      {
         int earlier = raw.FindIndex(0, i, r => covers(r, rule));

         if (earlier >= 0)
         {
            found.Add($"warning: rule {i} ({Rules.text_of(rule.get("behavior"))} -> " +
                      $"{Rules.text_of(rule.get("script"))}) never runs: rule {earlier} is tried first and holds " +
                      "whenever it does");
         }
      }

      return found;
   }

   /// <summary>A rule in words.</summary>
   public static string describe(JsonObject rule)
   {
      string? named(string key) => Rules.is_set(rule.get(key)) ? Rules.text_of(rule.get(key)) : null;
      IEnumerable<string?> parts =
      [
         $"facing a {JsonText.repr(rule.get("behavior"))} cell",
         named("facing") is string facing ? $"facing {facing}" : null,
         named("vehicle") is string vehicle ? $"as {vehicle}" : null,
         named("flag") is string flag ? $"flag {flag} set" : null,
         Rules.is_set(rule.get("same_level")) ? "same level" : null,
         Rules.is_set(rule.get("after_actions")) ? "after the field actions" : null,
      ];
      return $"{string.Join(", ", parts.OfType<string>())} -> {Rules.text_of(rule.get("script"))}";
   }

   /// <summary>Whether an earlier rule holds whenever a later one does.</summary>
   private static bool covers(JsonObject earlier, JsonObject later)
   {
      return Equals(earlier.get("behavior"), later.get("behavior")) &&
             Rules.is_set(earlier.get("after_actions")) == Rules.is_set(later.get("after_actions")) &&
             conditions.All(k => earlier.get(k) is null || Equals(earlier.get(k), later.get(k))) &&
             (!Rules.is_set(earlier.get("same_level")) || Rules.is_set(later.get("same_level")));
   }

   private static JsonObject clean(JsonObject rule)
   {
      JsonObject kept = [];

      foreach (string key in keys)
      {
         object? value = rule.get(key);

         if (value is not (null or "") && !(switches.Contains(key) && value is false))
         {
            kept[key] = value;
         }
      }

      return kept;
   }

   private static JsonArray copy(JsonObject world) => (JsonArray)JsonValues.copy(world.array(KEY) ?? [])!;

   private static void check_index(JsonArray raw, int index)
   {
      if (index < 0 || index >= raw.Count)
      {
         throw new DocumentError($"no interaction rule {index}");
      }
   }

   private static List<Interaction> compile(JsonObject world, JsonArray raw, ScriptNames names)
   {
      return WorldLinks.interactions(new JsonObject { [KEY] = raw }, behavior_names(world),
                                     MovementModes.names(world).Where(n => n.Length > 0).ToList(), names);
   }

   private static void store(JsonObject world, JsonArray raw)
   {
      Edits.refuse(() => compile(world, raw, ScriptNames.any));

      if (raw.Count > 0)
      {
         world[KEY] = raw;
      }
      else
      {
         world.Remove(KEY);
      }
   }
}
