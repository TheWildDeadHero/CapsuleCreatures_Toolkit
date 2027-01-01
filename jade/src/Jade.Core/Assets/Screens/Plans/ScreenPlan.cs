using Jade.Core.Json;

namespace Jade.Core.Assets.Screens.Plans;

/// <summary>Reads a screen plan: its layers, palettes, windows and sprites, its frame order, fades and exit.</summary>
/// <param name="data">The plan.</param>
public sealed class ScreenPlan(JsonObject data)
{
   /// <summary>The schema of plans.</summary>
   public const string SCHEMA = "capsule.screen-plan/1";

   /// <summary>The transition over what is below, before the setup.</summary>
   public const string OPEN = "open";

   /// <summary>The transition after the setup.</summary>
   public const string IN = "in";

   /// <summary>The transition before the screen leaves.</summary>
   public const string OUT = "out";

   /// <summary>Display modes there are.</summary>
   public const int MODES = 3;

   private static readonly int[][] layers_of_mode = [[0, 1, 2, 3], [0, 1, 2], [2, 3]];
   private static readonly int[][] affine_of_mode = [[], [2], [2, 3]];

   /// <summary>The transitions of a plan.</summary>
   public static IReadOnlyList<string> TRANSITIONS { get; } = [OPEN, IN, OUT];

   /// <summary>The plan's JSON.</summary>
   public JsonObject data { get; } = data;

   /// <summary>Its name.</summary>
   public string name => data.text("name") ?? "";

   /// <summary>Its display mode, or null when it is none.</summary>
   public int? given_mode => data.get("mode", 0L) is long mode and >= 0 and < MODES ? (int)mode : null;

   /// <summary>Its display mode; 0 for one that is none.</summary>
   public int mode => given_mode ?? 0;

   /// <summary>Its layers.</summary>
   public IReadOnlyList<PlanLayer> layers => items(PlanFields.LAYERS).Select(i => new PlanLayer(i, mode)).ToList();

   /// <summary>Its palettes.</summary>
   public IReadOnlyList<PlanPalette> palettes => items(PlanFields.PALETTES).Select(i => new PlanPalette(i)).ToList();

   /// <summary>Its text windows.</summary>
   public IReadOnlyList<PlanWindow> windows => items(PlanFields.WINDOWS).Select(i => new PlanWindow(i)).ToList();

   /// <summary>Its sprites' tiles.</summary>
   public IReadOnlyList<PlanSheet> sheets => items(PlanFields.SHEETS).Select(i => new PlanSheet(i)).ToList();

   /// <summary>Its sprites.</summary>
   public IReadOnlyList<PlanSprite> sprites => items(PlanFields.SPRITES).Select(i => new PlanSprite(i)).ToList();

   /// <summary>Its frame's steps, or null when they are no list of words.</summary>
   public IReadOnlyList<string>? steps
   {
      get
      {
         return !data.ContainsKey("steps") ? PlanWords.default_steps
            : data.array("steps") is JsonArray given && given.All(s => s is string) ? given.OfType<string>().ToList()
               : null;
      }
   }

   /// <summary>How its fades go on.</summary>
   public FadeStyle fade_style
   {
      get
      {
         FadeStyle known = PlanWords.handheld;
         return data.child("fade_style") is not JsonObject given ? known
            : new FadeStyle((int)given.integer("step", known.step),
                            (int)given.integer("finish_calls", known.finish_calls),
                            given.get("alternate") as bool? ?? known.is_alternating, given.text("rounding") ??
                               known.rounding);
      }
   }

   /// <summary>How it leaves.</summary>
   public PlanExit exit
   {
      get
      {
         JsonObject? given = data.child("exit");
         return new PlanExit(given?.text("call") ?? PlanExit.CLOSE, given?.text("next") ?? "");
      }
   }

   /// <summary>Calls its out fade takes.</summary>
   public int out_calls => PlanFade.of(transition(OUT))?.frames(fade_style).Count ?? 0;

   /// <summary>The layers a display mode has.</summary>
   public static IReadOnlyList<int> layers_of(int mode) => layers_of_mode[mode];

   /// <summary>Whether a layer turns and scales in a mode.</summary>
   public static bool is_affine(int mode, int bg) => affine_of_mode[mode].Contains(bg);

   /// <summary>The items of a section.</summary>
   public IReadOnlyList<JsonObject> items(string section) => (data.array(section) ?? []).objects().ToList();

   /// <summary>A transition as the plan has it: a preset's name or an object.</summary>
   public object? transition(string which)
   {
      return (data.child("transitions") ?? []).get(which, which == IN ? "from_black" : "to_black");
   }

   /// <summary>The layers by number: those of the plan, and with "later" those the screen applies itself too.</summary>
   public SortedDictionary<int, PlanLayer> active_layers(bool later)
   {
      SortedDictionary<int, PlanLayer> active = [];

      foreach (PlanLayer layer in layers.Where(l => !l.is_later).Concat(layers.Where(l => later && l.is_later)))
      {
         active[layer.bg] = layer;
      }

      return active;
   }

   /// <summary>The tiles of all its windows.</summary>
   public long window_tiles => windows.Sum(w => w.storage.tiles);

   /// <summary>The bytes of these tiles.</summary>
   public long window_bytes => windows.Sum(w => w.storage.bytes);

   /// <summary>The state of one of its fades after a call, or null when it has none.</summary>
   public FadeState? fade_at(string which, int call)
   {
      if (PlanFade.of(transition(which)) is not PlanFade fade)
      {
         return null;
      }

      List<(int background, int sprites)> frames = fade.frames(fade_style);
      (int background, int sprites) = frames[Math.Min(call, frames.Count - 1)];
      return new FadeState(background, sprites, ScreenColors.number_of(fade.color), fade.mask, fade_style.rounding);
   }
}
