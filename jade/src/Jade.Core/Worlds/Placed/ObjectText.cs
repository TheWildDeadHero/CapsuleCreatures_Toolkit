using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>Objects and their pages in words.</summary>
public static class ObjectText
{
   /// <summary>What an object is and does, in a line.</summary>
   public static string describe(JsonObject data)
   {
      string text(string key, string missing) => Rules.text_of(data.get(key, missing));
      string movement = text("movement", ObjectEdits.STATIC);

      if (ObjectEdits.RANGED.Contains(movement))
      {
         movement += data.ContainsKey("range") ? data.array("range") is { Count: 2 } ? $" {range(data.get("range"))}"
            : ""
                                               : " 1x1";
      }

      if (arguments(data.child("movement_args")) is { Length: > 0 } settings)
      {
         movement += $" ({settings})";
      }

      List<string> parts =
         [$"{text("sprite", "?")}, {movement}, facing {text("facing", "down")}", .. motion(data, true)];

      if (data.child("spotter") is JsonObject spotter)
      {
         string until = spotter.ContainsKey("until") ? $" until {Rules.text_of(spotter.get("until"))}" : "";
         parts.Add($"spotter, sight {Rules.text_of(spotter.get("sight"))}{until}");
      }

      if (data.ContainsKey("script"))
      {
         parts.Add($"talk: {text("script", "")}");
      }

      if (data.ContainsKey("flag"))
      {
         parts.Add($"hidden while {text("flag", "")}");
      }

      if (Rules.is_set(data.get("self_switches")))
      {
         parts.Add("self switches");
      }

      if (data.array("pages") is { Count: > 0 } pages)
      {
         parts.Add($"{pages.Count} page(s)");
      }

      if (Rules.is_set(data.get("elevation")))
      {
         parts.Add($"level {text("elevation", "")}");
      }

      return string.Join("; ", parts);
   }

   /// <summary>A page in a line.</summary>
   public static string describe_page(JsonObject page)
   {
      string start = $"when {describe_when(page.child("when"))}: ";

      if (Rules.is_set(page.get("hidden")))
      {
         return $"{start}hidden";
      }

      List<string> parts = new[] { "sprite", "movement", "facing", "script" }.Where(page.ContainsKey)
         .Select(key => $"{key} {Rules.text_of(page.get(key))}").ToList();

      if (page.ContainsKey("range"))
      {
         parts.Add($"range {range(page.get("range"))}");
      }

      parts.AddRange(motion(page, false));
      return start + (parts.Count > 0 ? string.Join(", ", parts) : "nothing");
   }

   /// <summary>A page's conditions.</summary>
   public static string describe_when(JsonObject? when)
   {
      if (when is null)
      {
         return "?";
      }

      List<string> parts = [];

      if (when.ContainsKey("flag"))
      {
         parts.Add(Rules.text_of(when.get("flag")));
      }

      if (when.ContainsKey("var"))
      {
         string how = Rules.is_set(when.get("equal")) ? "==" : ">=";
         parts.Add($"{Rules.text_of(when.get("var"))} {how} {Rules.text_of(when.get("value", "?"))}");
      }

      if (Rules.is_set(when.get("self")))
      {
         parts.Add("self " + (when.array("self") is JsonArray letters
                                 ? string.Join('+', letters.Select(Rules.text_of))
                                 : Rules.text_of(when.get("self"))));
      }

      return parts.Count > 0 ? string.Join(", ", parts) : "nothing";
   }

   private static string range(object? value)
   {
      return value is JsonArray { Count: 2 } box ? $"{Rules.text_of(box[0])}x{Rules.text_of(box[1])}" : "?";
   }

   private static string arguments(JsonObject? given)
   {
      return string.Join("; ", (given ?? []).Select(entry => entry.Value switch
      {
         true => entry.Key.Replace('_', ' '),
         JsonArray list => $"{entry.Key} {string.Join(", ", list.Select(Rules.text_of))}",
         _ => $"{entry.Key} {Rules.text_of(entry.Value)}",
      }));
   }

   /// <summary>Speed, frequency, options, route and trigger.</summary>
   /// <param name="data">An object or a page.</param>
   /// <param name="leaves_defaults">Whether what is the default anyway is left out.</param>
   private static List<string> motion(JsonObject data, bool leaves_defaults)
   {
      List<string> parts = [];

      void add(string key, object usual)
      {
         if (data.ContainsKey(key) && !(leaves_defaults && Equals(data.get(key), usual)))
         {
            parts.Add($"{key} {Rules.text_of(data.get(key))}");
         }
      }

      add("speed", (long)ObjectCompiler.DEFAULT_SPEED);
      add("frequency", (long)ObjectCompiler.DEFAULT_FREQUENCY);

      if (data.child("options") is JsonObject options && !(leaves_defaults && options.Count == 0))
      {
         List<string> named = [.. options.Where(o => o.Value is true).Select(o => o.Key),
                               .. options.Where(o => o.Value is false).Select(o => $"no {o.Key}")];
         parts.Add($"options {(named.Count > 0 ? string.Join(", ", named) : "default")}");
      }

      if (data.child("route") is JsonObject route)
      {
         string how = Rules.is_set(route.get("repeat", true)) ? "" : ", once";
         parts.Add($"route of {route.array("steps")?.Count ?? 0} step(s){how}");
      }

      add("trigger", ObjectEdits.ACTION);
      return parts;
   }
}
