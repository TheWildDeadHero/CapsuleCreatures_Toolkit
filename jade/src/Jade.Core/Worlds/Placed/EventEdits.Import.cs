using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <content>Events of maps from another world.</content>
public static partial class EventEdits
{
   private static readonly (string kind, (string key, string names)[] needs)[] scripted =
   [
      (TRIGGERS, [("script", "script"), ("var", "var")]), (SIGNS, [("script", "script"), ("flag", "flag")]),
   ];

   /// <summary>
   /// Fits the events of maps from another world: warps lead to the maps that came along, and those to others, like
   /// triggers and signs whose scripts, flags or variables this world lacks, are left out.
   /// </summary>
   /// <param name="maps">The maps' copies by their new names.</param>
   /// <param name="parts">The maps' names there and here.</param>
   /// <param name="names">What the scripts here have, or why they can't be read.</param>
   /// <returns>What was left out, in lines.</returns>
   internal static List<string> import(IReadOnlyDictionary<string, JsonObject> maps, IReadOnlyList<ImportedPart> parts,
                                       Compiled<ScriptNames> names)
   {
      Dictionary<string, string> new_names = parts.ToDictionary(p => p.name, p => p.new_name);
      List<string> lines = [];

      foreach ((string name, JsonObject map) in maps)
      {
         if (!map.TryGetValue(AREA, out object? area))
         {
            continue;
         }

         if (area is string root && new_names.TryGetValue(root, out string? here))
         {
            map[AREA] = here;
         }
         else
         {
            lines.Add($"map {name}: its area {JsonText.repr(area)} was not imported; it is its own area now");
            map.Remove(AREA);
         }
      }

      int left_out = import_warps(maps, new_names) + maps.Values.Sum(map => import_scripted(map, names.value));

      foreach (JsonObject map in maps.Values)
      {
         tidy(map);
      }

      if (left_out > 0)
      {
         string why = names.error ?? "they name maps not imported, or scripts, flags or variables this world lacks";
         lines.Add($"events: {left_out} left out ({why})");
      }

      return lines;
   }

   private static int import_warps(IReadOnlyDictionary<string, JsonObject> maps, Dictionary<string, string> new_names)
   {
      Dictionary<string, List<JsonObject>> warps = maps.ToDictionary(m => m.Key, m => of(m.Value, WARPS));
      Dictionary<string, bool[]> kept = warps.ToDictionary(
         w => w.Key, w => w.Value.Select(warp => new_names.ContainsKey(warp.text("to") ?? "")).ToArray());
      bool has_changed = true;

      // A warp onto one that is left out has nowhere to land, so it goes too.
      while (has_changed)
      {
         has_changed = false;

         foreach ((string name, List<JsonObject> listed) in warps)
         {
            foreach ((int i, JsonObject warp) in listed.Index().Where(w => kept[name][w.Index]))
            {
               bool[] there = kept[new_names[warp.text("to")!]];

               if (warp.get("warp", 0L) is not (long and >= 0 and long number) || number >= there.Length ||
                   !there[number])
               {
                  kept[name][i] = false;
                  has_changed = true;
               }
            }
         }
      }

      foreach ((string name, List<JsonObject> listed) in warps.Where(w => maps[w.Key].child(EVENTS) is not null))
      {
         JsonArray moved = [];

         foreach ((_, JsonObject warp) in listed.Index().Where(w => kept[name][w.Index]))
         {
            string there = new_names[warp.text("to")!];
            JsonObject copy = JsonValues.copy_object(warp);
            copy["to"] = there;
            copy["warp"] = (long)kept[there].Take((int)warp.integer("warp", 0)).Count(is_kept => is_kept);
            moved.Add(copy);
         }

         maps[name].child(EVENTS)![WARPS] = moved;
      }

      return kept.Values.Sum(flags => flags.Count(is_kept => !is_kept));
   }

   private static int import_scripted(JsonObject map, ScriptNames? known)
   {
      if (map.child(EVENTS) is not JsonObject events)
      {
         return 0;
      }

      int left_out = 0;

      foreach ((string kind, (string key, string names)[] needs) in scripted)
      {
         JsonArray given = events.array(kind) ?? [];
         JsonArray kept = new(given.Where(item => item is JsonObject data && known is not null && needs.All(
            need => data.get(need.key) is not object name || ObjectEdits.is_known(known, need.names, name))));
         events[kind] = kept;
         left_out += given.Count - kept.Count;
      }

      return left_out;
   }

   private static void tidy(JsonObject map)
   {
      if (map.child(EVENTS) is not JsonObject events)
      {
         return;
      }

      foreach (string kind in events.Where(e => e.Value is null or JsonArray { Count: 0 }).Select(e => e.Key).ToList())
      {
         events.Remove(kind);
      }

      if (events.Count == 0)
      {
         map.Remove(EVENTS);
      }
   }
}
