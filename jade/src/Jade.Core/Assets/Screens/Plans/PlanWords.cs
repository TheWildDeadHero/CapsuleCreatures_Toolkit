using System.Text.RegularExpressions;
using Jade.Core.Engine;

namespace Jade.Core.Assets.Screens.Plans;

/// <summary>The words of a screen plan with the names the engine's headers have for them. Without the engine they are
/// those of the engine this editor was made with.</summary>
public static partial class PlanWords
{
   private const string SCREEN = "capsule/screen/screen.h";
   private const string SPRITES = "capsule/screen/sprites.h";
   private const string FADE = "capsule/screen/fade.h";
   private const string VIDEO = "capsule/hal/video.h";
   private const string PALETTE = "capsule/gfx/palette.h";
   private const string SHAPE_PREFIX = "OBJ_";
   private const string AFFINE_PREFIX = "kAffine";
   private const int MOST_SPRITES = 64;
   private const int MOST_STEPS = 8;
   private const int STYLE_VALUES = 4;

   private static readonly string[] known_steps = ["Tasks", "Animate", "BuildOam", "CopyTilemaps", "Fade", "Main"];
   private static readonly string[] known_affine = ["kAffineOff", "kAffineNormal", "kAffineDouble"];

   private static readonly (string word, string name)[] known_presets =
      [("none", "kNoTransition"), ("to_black", "kFadeToBlack"), ("from_black", "kFadeFromBlack")];

   /// <summary>The steps of a screen's frame.</summary>
   public static OrderedDictionary<string, string> steps => words(SCREEN, "Step", "", known_steps);

   /// <summary>The shapes of sprites.</summary>
   public static OrderedDictionary<string, string> shapes =>
      words(VIDEO, "ObjShape", SHAPE_PREFIX, ["OBJ_SQUARE", "OBJ_WIDE", "OBJ_TALL"]);

   /// <summary>How sprites are drawn.</summary>
   public static OrderedDictionary<string, string> modes =>
      words(VIDEO, "ObjMode", "", ["Normal", "SemiTransparent", "Window"]);

   /// <summary>How a fade rounds.</summary>
   public static OrderedDictionary<string, string> roundings => words(PALETTE, "Rounding", "", ["Truncate", "Floor"]);

   /// <summary>Whether sprites turn and scale.</summary>
   public static OrderedDictionary<string, string> affine
   {
      get
      {
         List<string> found = affine_name().Matches(EngineHeader.text_of(SPRITES)).Select(m =>
            m.Groups["name"].Value).ToList();
         return named(found.Count > 0 ? found : known_affine, AFFINE_PREFIX);
      }
   }

   /// <summary>The transitions the engine has a name for.</summary>
   public static Dictionary<string, string> presets
   {
      get
      {
         string text = EngineHeader.text_of(SCREEN);
         return known_presets.Where(p => text.Length == 0 || Regex.IsMatch(text, $@"\b{p.name}\b"))
                             .ToDictionary(p => p.word, p => p.name);
      }
   }

   /// <summary>The frame order of a screen that names none.</summary>
   public static IReadOnlyList<string> default_steps
   {
      get
      {
         Match found = default_order().Match(EngineHeader.text_of(SCREEN));
         return (found.Success ? names_of(found) : known_steps[..^1]).Select(snake).ToList();
      }
   }

   /// <summary>The fade of the handheld games.</summary>
   public static FadeStyle handheld
   {
      get
      {
         string[] values = names_of(handheld_fade().Match(EngineHeader.text_of(FADE))).ToArray();
         return values.Length == STYLE_VALUES && int.TryParse(values[0], out int step) &&
                int.TryParse(values[1], out int finish)
            ? new FadeStyle(step, finish, values[2] == "true", snake(values[3]))
            : FadeStyle.KNOWN;
      }
   }

   /// <summary>Most sprites of a screen.</summary>
   public static int max_sprites => (int)EngineFolder.header_constant(SPRITES, "kMaxSprites", MOST_SPRITES);

   /// <summary>Most steps of a screen's frame.</summary>
   public static int max_steps => (int)EngineFolder.header_constant(SCREEN, "kMaxSteps", MOST_STEPS);

   /// <summary>Whether the engine has a function that leaves a screen.</summary>
   public static bool has_exit(string call)
   {
      string text = EngineHeader.text_of(SCREEN);
      return text.Length == 0 || Regex.IsMatch(text, $@"\bvoid\s+{Regex.Escape(call)}\s*\(");
   }

   private static OrderedDictionary<string, string> words(string header, string name, string prefix,
                                                          IReadOnlyList<string> known)
   {
      List<string> found = EngineHeader.values(header, name);
      return named(found.Count > 0 ? found : known, prefix);
   }

   private static OrderedDictionary<string, string> named(IReadOnlyList<string> names, string prefix)
   {
      OrderedDictionary<string, string> found = [];

      foreach (string name in names)
      {
         found[snake(name[prefix.Length..])] = name;
      }

      return found;
   }

   /// <summary>The names of a list in braces, without what stands before "::".</summary>
   private static IEnumerable<string> names_of(Match list)
   {
      return list.Groups["body"].Value.Split(',').Select(n => n.Trim().Split("::")[^1]).Where(n => n.Length > 0);
   }

   private static string snake(string name) => camel_boundary().Replace(name, "_").ToLowerInvariant();

   [GeneratedRegex("(?<=[a-z0-9])(?=[A-Z])")]
   private static partial Regex camel_boundary();

   [GeneratedRegex(@"constexpr\s+uint8_t\s+(?<name>kAffine\w+)\s*=")]
   private static partial Regex affine_name();

   [GeneratedRegex(@"kDefaultSteps\[\]\s*=\s*\{(?<body>[^}]*)\}")]
   private static partial Regex default_order();

   [GeneratedRegex(@"kHandheldFade\s*=\s*\{(?<body>[^}]*)\}")]
   private static partial Regex handheld_fade();
}
