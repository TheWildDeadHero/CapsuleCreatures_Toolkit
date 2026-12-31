using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>The world's locations: named places with a banner and a preview shown on entering their maps.</summary>
public static partial class Locations
{
   /// <summary>When a preview shows.</summary>
   public static readonly IReadOnlyList<string> SHOWS = [ALWAYS, "first"];

   /// <summary>The settings of a banner style that are colors.</summary>
   public static readonly IReadOnlyList<string> COLORS = ["ink", "shadow", "fill", "border"];

   private const string ALWAYS = "always";
   private const string STYLES = "banner_styles";
   private const string LOCATIONS = "locations";
   private const string LOCATION = "location";
   private const string BANNER = "banner";
   private const string PREVIEW = "preview";
   private const string SEQUENCES = "sequences";
   private const string SEQUENCE = "sequence";
   private const string WHEN = "when";
   private const string FRAME = "frame";
   private const string DEFAULT_TRANSITION = "fade";

   // -- reading ---------------------------------------------------------------------------------------------------

   /// <summary>The transition of warps that name none.</summary>
   public static string transition(JsonObject world) => world.text("transition") ?? DEFAULT_TRANSITION;

   /// <summary>The banner styles by name.</summary>
   public static JsonObject styles(JsonObject world) => world.child(STYLES) ?? [];

   /// <summary>The locations by key.</summary>
   public static JsonObject all(JsonObject world) => world.child(LOCATIONS) ?? [];

   /// <summary>The preview sequences of a location, in order.</summary>
   public static List<JsonObject> sequences(JsonObject world, string key)
   {
      return find(world, key).child(PREVIEW)?.array(SEQUENCES)?.objects().ToList() ?? [];
   }

   /// <summary>The location a map is in, or null.</summary>
   public static string? of_map(JsonObject map) => map.text(LOCATION);

   /// <summary>The maps in a location.</summary>
   public static List<string> maps_of(World world, string key)
   {
      return world.map_names.Where(name => world.map_head(name).location == key).ToList();
   }

   private static JsonObject find(JsonObject world, string key)
   {
      return all(world).child(key) ?? throw new DocumentError(
         $"no location {JsonText.repr(key)} (locations: {listed(all(world).Keys)})");
   }

   private static string listed(IEnumerable<string> names) => string.Join(", ", names.DefaultIfEmpty("none"));

   // -- texts -----------------------------------------------------------------------------------------------------

   /// <summary>A banner style in a line.</summary>
   public static string describe_style(object? value)
   {
      if (value is not JsonObject style)
      {
         return "?";
      }

      string look = style.TryGetValue(FRAME, out object? frame) ? $"frame {Rules.text_of(frame)}" : "plain box";
      return $"{look}; ink {setting(style, "ink")}, fill {setting(style, "fill")}; {setting(style, "frames")} " +
             $"frames, " +
             $"slide {setting(style, "slide")}";
   }

   private static string setting(JsonObject style, string key)
   {
      return Rules.text_of(style.get(key, LocationCompiler.DEFAULTS[key]));
   }

   /// <summary>A preview entry in a line.</summary>
   public static string describe_sequence(JsonObject entry)
   {
      List<string> when = conditions_of(entry);
      return Rules.text_of(entry.get(SEQUENCE, "?")) + (when.Count > 0 ? $" when {string.Join(" and ", when)}" : "");
   }

   /// <summary>The conditions of a preview entry.</summary>
   public static List<string> conditions_of(JsonObject entry)
   {
      return entry.get(WHEN) is string { Length: > 0 } one ? [one]
         : entry.array(WHEN)?.Select(Rules.text_of).ToList() ?? [];
   }

   /// <summary>A location in a line.</summary>
   public static string describe(object? value)
   {
      if (value is not JsonObject location)
      {
         return "?";
      }

      string text = $"{JsonText.repr(location.get("name", "?"))}; " +
                    (location.TryGetValue(BANNER, out object? banner) ? $"banner {Rules.text_of(banner)}"
                     : "no banner");
      return location.child(PREVIEW) is JsonObject preview
         ? $"{text}; preview ({Rules.text_of(preview.get("show", ALWAYS))}, {preview.array(SEQUENCES)?.Count ?? 0} " +
           $"sequence(s))"
         : text;
   }

   // -- checking --------------------------------------------------------------------------------------------------

   /// <summary>What is wrong with the world's locations, and places without one.</summary>
   /// <param name="world">The world.</param>
   /// <param name="map_name">A map, or null for the whole world.</param>
   public static List<MapNotice> notices(World world, string? map_name)
   {
      List<MapNotice> found = [];
      JsonObject locations = all(world.file.data);

      if (world.check_locations() is string error)
      {
         found.Add(new MapNotice(true, error, map_name));
      }

      if (map_name is null)
      {
         HashSet<string?> used = world.map_names.Select(name => world.map_head(name).location).ToHashSet();
         found.AddRange(locations.Keys.Where(key => !used.Contains(key)).Select(
            key => new MapNotice(false, $"location {JsonText.repr(key)} has no maps") { is_remark = true }));
      }

      if (locations.Count > 0)
      {
         found.AddRange((map_name is null ? world.map_names : [map_name])
            .Where(name => world.map_head(name).location is null)
            .Select(name =>
                    new MapNotice(false, $"map {name}: in no location (no banner or preview on entering it)", name)
            {
               is_remark = true,
            }));
      }

      return found;
   }
}
