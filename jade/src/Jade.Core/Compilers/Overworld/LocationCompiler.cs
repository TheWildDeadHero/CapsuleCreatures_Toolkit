using System.Collections.Frozen;
using System.Text.Json;
using Jade.Core.Compilers.Sequences;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Overworld;

/// <summary>The look of a location's name banner.</summary>
/// <param name="name">Its name.</param>
/// <param name="tiles">Nine tiles of 64 palette entries, or null for a plain box.</param>
/// <param name="palette">Its 15 colors, BGR555.</param>
/// <param name="frames">Frames it stays.</param>
/// <param name="slide">Pixels it slides per frame.</param>
public sealed record BannerStyle(string name, IReadOnlyList<byte[]>? tiles, IReadOnlyList<int> palette, int frames,
                                 int slide);

/// <summary>A location.</summary>
/// <param name="name">Its name in the world.</param>
/// <param name="codes">The codes of its shown name.</param>
/// <param name="banner">Its banner style's number, or 255.</param>
/// <param name="rule">1 when its preview shows on the first visit only.</param>
/// <param name="first">Its first preview's number.</param>
/// <param name="count">Its number of previews.</param>
public sealed record CompiledLocation(string name, IReadOnlyList<int> codes, int banner, int rule, int first,
                                      int count);

/// <summary>A picture shown on entering a location.</summary>
/// <param name="conditions">The encounter conditions it needs, as bits.</param>
/// <param name="sequence">The sequence's file.</param>
public sealed record LocationPreview(int conditions, string sequence);

/// <summary>The locations of a world.</summary>
/// <param name="styles">Banner styles.</param>
/// <param name="locations">Locations.</param>
/// <param name="previews">Their previews.</param>
/// <param name="map_location">The location's number of each map that has one.</param>
/// <param name="transition">The number of the world's own transition.</param>
public sealed record CompiledLocations(IReadOnlyList<BannerStyle> styles, IReadOnlyList<CompiledLocation> locations,
                                       IReadOnlyList<LocationPreview> previews,
                                       IReadOnlyDictionary<string, int> map_location, int transition);

/// <summary>The placeholders and terms a game's field texts can use.</summary>
public sealed class FieldTexts
{
   private const int VARIABLE_WIDTH = 10;

   private readonly CodePage codepage;
   private readonly TextRules rules;
   private readonly Dictionary<int, int> widths = [];

   private FieldTexts(JsonObject manifest, CodePage codepage)
   {
      this.codepage = codepage;
      JsonObject declared = manifest.child("placeholders") ??
                            throw new ManifestError("placeholders: an object of name -> binding");
      JsonObject? terms = manifest.child("terms");
      OrderedDictionary<string, int> codes = CodePage.field_placeholders(declared.Keys);
      rules = TextRules.field(codes, terms);

      foreach ((string name, object? binding) in declared)
      {
         widths[codes[name]] = width(binding as JsonObject, terms, $"placeholder {{{name}}}");
      }
   }

   /// <summary>Reads what a scripts manifest declares, or null when it declares nothing.</summary>
   public static FieldTexts? load(string? path, CodePage codepage)
   {
      if (path is null)
      {
         return null;
      }

      try
      {
         JsonObject manifest = JsonText.load(path);
         return manifest.ContainsKey("placeholders") ? new FieldTexts(manifest, codepage) : null;
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         throw new ManifestError($"world scripts: cannot read {path}: {WorldFiles.reason(e)}");
      }
      catch (ManifestError e)
      {
         throw new ManifestError($"world scripts: {e.Message}");
      }
   }

   /// <summary>The codes of a text.</summary>
   public List<int> encode(string text, string where) => codepage.encode(text, where, rules);

   /// <summary>Characters a line of codes shows at most.</summary>
   public int cells(IReadOnlyList<int> codes)
   {
      int count = 0;
      int at = 0;

      while (codes[at] != TextCodes.END)
      {
         if (codes[at] is TextCodes.CONTROL or TextCodes.PLACEHOLDER)
         {
            count += codes[at] == TextCodes.PLACEHOLDER ? widths.GetValueOrDefault(codes[at + 1]) : 0;
            at += 2;
            continue;
         }

         count += codes[at] <= TextCodes.MAX_GLYPH ? 1 : 0;
         at++;
      }

      return count;
   }

   private int width(JsonObject? binding, JsonObject? terms, string where)
   {
      if (binding?.TryGetValue("name", out object? slot) == true)
      {
         return slot is long and >= 1 and <= TextCodes.MAX_PLACEHOLDER_CODES and long size
            ? (int)size
            : throw new ManifestError($"{where}: a name slot holds 1-{TextCodes.MAX_PLACEHOLDER_CODES} characters");
      }

      if (binding?.TryGetValue("term", out object? concept) == true)
      {
         object? term = concept is string named ? terms?.get(named) : null;
         string? text = term as string ?? (term as JsonObject)?.text(binding.text("form") ?? "one");
         return codepage.encode(text, where, new TextRules { markup = false }).Count - 1;
      }

      // A variable, or a number of a record: at most ten digits.
      return binding is null || !(binding.ContainsKey("var") || binding.ContainsKey("record"))
         ? throw new ManifestError($"{where}: a binding with one of name, var, term, record")
         : VARIABLE_WIDTH;
   }
}

/// <summary>Compiles a world's locations: banner styles, names and previews.</summary>
public static class LocationCompiler
{
   /// <summary>Characters of a banner's name.</summary>
   public const int MAX_NAME = 28;

   /// <summary>Locations of a world.</summary>
   public const int MAX_LOCATIONS = 255;

   /// <summary>Banner styles of a world.</summary>
   public const int MAX_STYLES = 254;

   /// <summary>Previews of a location.</summary>
   public const int MAX_PREVIEWS = 8;

   /// <summary>Frames a banner can stay.</summary>
   public const int MAX_BANNER_FRAMES = 65535;

   /// <summary>Pixels a banner can slide per frame.</summary>
   public const int MAX_BANNER_SLIDE = 64;

   /// <summary>Side of a banner's frame image, pixels.</summary>
   public const int FRAME_SIZE = FRAME_TILES * Tile.SIZE;

   private const int FRAME_TILES = 3;
   private const int NO_BANNER = 0xFF;
   private const string ALWAYS = "always";
   private const string FIRST = "first";

   /// <summary>What a banner style without a setting has.</summary>
   public static readonly IReadOnlyDictionary<string, object> DEFAULTS = new OrderedDictionary<string, object>
   {
      ["ink"] = "#f8f8f8", ["shadow"] = "#303030", ["fill"] = "#284878", ["border"] = "#f8f8f8", ["frames"] = 120L,
      ["slide"] = 8L,
   };

   private static readonly string[] color_keys = ["ink", "shadow", "fill", "border"];
   private static readonly FrozenSet<string> style_keys =
      ["frame", "ink", "shadow", "fill", "border", "frames", "slide"];
   private static readonly FrozenSet<string> location_keys = ["name", "banner", "preview"];
   private static readonly FrozenSet<string> preview_keys = ["show", "sequences"];
   private static readonly FrozenSet<string> variant_keys = ["when", "sequence"];

   /// <summary>Compiles the locations.</summary>
   /// <param name="world">The world.</param>
   /// <param name="folder">Its folder.</param>
   /// <param name="maps">The maps' manifests.</param>
   /// <param name="codepage">The game's code page.</param>
   /// <param name="texts">The game's placeholders, or null when it has none.</param>
   public static CompiledLocations compile(JsonObject world, string folder, IReadOnlyDictionary<string,
                                           JsonObject> maps,
                                           CodePage codepage, FieldTexts? texts)
   {
      object? transition = world.get("transition", "fade");

      if (!EventCompiler.TRANSITIONS.holds(transition))
      {
         throw new ManifestError($"world transition: one of {string.Join(", ", EventCompiler.TRANSITIONS)}");
      }

      if (world.get("banner_styles", new JsonObject()) is not JsonObject { Count: <= MAX_STYLES } raw_styles)
      {
         throw new ManifestError($"world banner_styles: an object of up to {MAX_STYLES} styles");
      }

      List<BannerStyle> styles = raw_styles.Select(s => compile_style(s.Key, s.Value, folder)).ToList();

      if (world.get("locations", new JsonObject()) is not JsonObject { Count: <= MAX_LOCATIONS } raw_locations)
      {
         throw new ManifestError($"world locations: an object of up to {MAX_LOCATIONS} locations");
      }

      List<string> conditions = EncounterCompiler.condition_names(world);
      List<LocationPreview> previews = [];
      List<CompiledLocation> locations = [];

      foreach ((string name, object? raw) in raw_locations)
      {
         string where = $"location {JsonText.repr(name)}";
         JsonObject given = Rules.keys(raw, location_keys, where);
         List<int> codes = encode_name(given.get("name"), where, codepage, texts);
         int banner = NO_BANNER;

         if (given.TryGetValue("banner", out object? wanted))
         {
            banner = raw_styles.Keys.ToList().position(wanted);

            if (banner < 0)
            {
               throw new ManifestError($"{where}: unknown banner style {JsonText.repr(wanted)}");
            }
         }

         int first = previews.Count;
         int rule = given.ContainsKey("preview")
            ? compile_preview(given["preview"], $"{where} preview", folder, conditions, codepage, previews)
            : 0;
         locations.Add(new CompiledLocation(name, codes, banner, rule, first, previews.Count - first));
      }

      if (DisplayNames.repeated(raw_locations.Select(
             l => ($"location {JsonText.repr(l.Key)}", ((JsonObject)l.Value!).text("name")!)), world) is string repeat)
      {
         throw new ManifestError(repeat);
      }

      return new CompiledLocations(styles, locations, previews, places(maps, raw_locations.Keys.ToList()),
                                   EventCompiler.TRANSITIONS.position(transition));
   }

   private static OrderedDictionary<string, int> places(IReadOnlyDictionary<string, JsonObject> maps,
                                                        List<string> locations)
   {
      OrderedDictionary<string, int> found = [];

      foreach ((string name, JsonObject map) in maps)
      {
         if (map.TryGetValue("location", out object? wanted))
         {
            found[name] = locations.holds(wanted) ? locations.position(wanted) : throw new ManifestError(
               $"map {JsonText.repr(name)}: unknown location {JsonText.repr(wanted)}");
         }
      }

      return found;
   }

   private static List<int> encode_name(object? raw, string where, CodePage codepage, FieldTexts? texts)
   {
      if (raw is not string name || name.Trim().Length == 0)
      {
         throw new ManifestError($"{where}: needs a name");
      }

      List<int> codes = texts?.encode(name, where) ??
                        codepage.encode(name, where, new TextRules { markup = false });
      int cells = texts?.cells(codes) ?? codes.Count - 1;
      return cells <= MAX_NAME ? codes : throw new ManifestError(
         $"{where}: name {JsonText.repr(name)} is {cells} characters; a banner fits {MAX_NAME}");
   }

   private static int compile_preview(object? raw, string where, string folder, List<string> conditions,
                                      CodePage codepage, List<LocationPreview> previews)
   {
      JsonObject preview = Rules.keys(raw, preview_keys, where);

      if (preview.get("show", ALWAYS) is not (ALWAYS or FIRST))
      {
         throw new ManifestError($"{where}: show is always or first");
      }

      if (preview.get("sequences") is not JsonArray { Count: >= 1 and <= MAX_PREVIEWS } listed)
      {
         throw new ManifestError($"{where}: sequences must list 1-8 entries");
      }

      for (int i = 0; i < listed.Count; i++)
      {
         string at = $"{where} {i + 1}";
         JsonObject variant = Rules.keys(listed[i], variant_keys, at);
         object? when = variant.get("when", new JsonArray());
         int mask = 0;

         foreach (object? condition in when as JsonArray ?? [when])
         {
            mask |= conditions.holds(condition) ? 1 << conditions.position(condition) : throw new ManifestError(
               $"{at}: unknown condition {JsonText.repr(condition)} (world encounter_conditions)");
         }

         string path = WorldFiles.resolve(folder, Rules.text_of(variant.get("sequence", "")));
         check_sequence(path, at, codepage);
         previews.Add(new LocationPreview(mask, path));
      }

      return preview.get("show") is FIRST ? 1 : 0;
   }

   private static void check_sequence(string path, string where, CodePage codepage)
   {
      try
      {
         SequenceCompiler.compile(JsonText.load(path), page: codepage);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         throw new ManifestError($"{where}: cannot read {path}: {WorldFiles.reason(e)}");
      }
      catch (Exception e) when (e is JsonException or ManifestError)
      {
         throw new ManifestError($"{where}: {Path.GetFileName(path)} does not compile: {e.Message}");
      }
   }

   private static BannerStyle compile_style(string name, object? raw, string folder)
   {
      string where = $"banner style {JsonText.repr(name)}";
      JsonObject style = Rules.keys(raw, style_keys, where);
      List<Color5> colors = color_keys.Select(key => color(style.get(key, DEFAULTS[key]), $"{where} {key}")).ToList();
      int frames = Manifests.integer(style.get("frames", DEFAULTS["frames"]), 1, MAX_BANNER_FRAMES,
                                     $"{where} frames");
      int slide = Manifests.integer(style.get("slide", DEFAULTS["slide"]), 1, MAX_BANNER_SLIDE, $"{where} slide");
      List<byte[]>? tiles = null;

      if (style.TryGetValue("frame", out object? frame))
      {
         // The frame has its border in the picture, so that color is not loaded.
         colors.RemoveAt(colors.Count - 1);
         tiles = read_frame(WorldFiles.resolve(folder, Rules.text_of(frame)), colors, where);
      }

      List<int> palette = colors.Select(c => c.bgr555).ToList();
      palette.AddRange(Enumerable.Repeat(0, Quantizer.MAX_COLORS - palette.Count));
      return new BannerStyle(name, tiles, palette, frames, slide);
   }

   private static Color5 color(object? value, string where)
   {
      return Color5.parse_rgb(value) is (byte r, byte g, byte b)
         ? Color5.from_rgb(r, g, b)
         : throw new ManifestError($"{where}: expected a #rrggbb color, got {JsonText.repr(value)}");
   }

   private static List<byte[]> read_frame(string path, List<Color5> colors, string where)
   {
      PixelImage image;

      try
      {
         image = PngFile.read(path);
      }
      catch (Exception e) when (e is ManifestError or IOException or UnauthorizedAccessException)
      {
         throw new ManifestError($"{where}: cannot read frame {path}: {e.Message}");
      }

      if ((image.w, image.h) != (FRAME_SIZE, FRAME_SIZE))
      {
         throw new ManifestError($"{where}: a banner frame is 24x24 (3x3 tiles), not {image.w}x{image.h}");
      }

      // Of two equal colors the later one is used, as the engine's tool does.
      Dictionary<Color5, int> index = [];

      for (int i = 0; i < colors.Count; i++)
      {
         index[colors[i]] = i + 1;
      }

      byte[] pixels = new byte[image.count];

      for (int i = 0; i < image.count; i++)
      {
         if (image.color_at(i) is not Color5 color)
         {
            continue;
         }

         if (!index.TryGetValue(color, out int entry))
         {
            if (colors.Count >= Quantizer.MAX_COLORS)
            {
               throw new ManifestError($"{where}: frame {path} has more than 15 colors (ink, shadow and fill " +
                                       "included)");
            }

            colors.Add(color);
            index[color] = entry = colors.Count;
         }

         pixels[i] = (byte)entry;
      }

      return Enumerable.Range(0, FRAME_TILES * FRAME_TILES).Select(t => Enumerable.Range(0, Tile.PIXELS).Select(p =>
      {
         int x = t % FRAME_TILES * Tile.SIZE + p % Tile.SIZE;
         int y = t / FRAME_TILES * Tile.SIZE + p / Tile.SIZE;
         return pixels[y * FRAME_SIZE + x];
      }).ToArray()).ToList();
   }
}
