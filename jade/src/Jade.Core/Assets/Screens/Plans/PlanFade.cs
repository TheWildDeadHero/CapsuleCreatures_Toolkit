using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Assets.Screens.Plans;

/// <summary>How a fade goes on from call to call.</summary>
/// <param name="step">How far each step goes.</param>
/// <param name="finish_calls">Calls it waits at its end.</param>
/// <param name="is_alternating">Whether backgrounds and sprites take turns.</param>
/// <param name="rounding">How colors round.</param>
public sealed record FadeStyle(int step, int finish_calls, bool is_alternating, string rounding)
{
   /// <summary>The rounding that always goes down.</summary>
   public const string FLOOR = "floor";

   private const int KNOWN_STEP = 2;
   private const int KNOWN_FINISH = 4;

   /// <summary>The handheld games' fade, when the engine is not there to say it.</summary>
   internal static readonly FadeStyle KNOWN = new(KNOWN_STEP, KNOWN_FINISH, true, FLOOR);
}

/// <summary>A fade's state for one picture.</summary>
/// <param name="background">How far the backgrounds are, 0-16.</param>
/// <param name="sprites">How far the sprites are.</param>
/// <param name="color">The color they go to.</param>
/// <param name="mask">The palette banks that fade: 16 of the backgrounds, then 16 of the sprites.</param>
/// <param name="rounding">How colors round.</param>
public sealed record FadeState(int background, int sprites, int color, uint mask, string rounding);

/// <summary>A fade between a screen's palettes and one color.</summary>
/// <param name="mask">The palette banks that fade: 16 of the backgrounds, then 16 of the sprites.</param>
/// <param name="delay">Calls between two steps; below 0, how much longer each step is.</param>
/// <param name="from">Where it starts, 0-16.</param>
/// <param name="to">Where it ends.</param>
/// <param name="color">The color, as the plan has it.</param>
public sealed record PlanFade(uint mask, int delay, int from, int to, object color)
{
   /// <summary>The colors are the palette's own.</summary>
   public const int CLEAR = 0;

   /// <summary>Everything has the fade's color.</summary>
   public const int FULL = 16;

   private const int MAX_CALLS = 4096;
   private const string BLACK = "#000000";
   private const string WHITE = "#f8f8f8";
   private const string NONE = "none";
   private const string ALL = "all";

   private static readonly string[] keys = ["mask", "delay", "from", "to", "color"];

   private static readonly OrderedDictionary<string, PlanFade?> presets = new()
   {
      [NONE] = null,
      ["to_black"] = new PlanFade(uint.MaxValue, 0, CLEAR, FULL, BLACK),
      ["from_black"] = new PlanFade(uint.MaxValue, 0, FULL, CLEAR, BLACK),
      ["to_white"] = new PlanFade(uint.MaxValue, 0, CLEAR, FULL, WHITE),
      ["from_white"] = new PlanFade(uint.MaxValue, 0, FULL, CLEAR, WHITE),
   };

   private static readonly OrderedDictionary<string, uint> masks = new()
   {
      [ALL] = uint.MaxValue, ["bg"] = ushort.MaxValue, ["obj"] = (uint)ushort.MaxValue << MapEntry.BANKS,
   };

   /// <summary>The names of the fades there are.</summary>
   public static IReadOnlyCollection<string> PRESETS => presets.Keys;

   /// <summary>The fade a transition stands for; null when it is none.</summary>
   /// <param name="value">A preset's name or an object.</param>
   /// <exception cref="DocumentError">It is neither.</exception>
   public static PlanFade? of(object? value)
   {
      if (value is string word)
      {
         return presets.TryGetValue(word, out PlanFade? preset) ? preset
            : throw new DocumentError($"transition {JsonText.repr(value)}: one of {string.Join(", ", presets.Keys)} or a " +
                                      "fade object");
      }

      if (value is not JsonObject given)
      {
         throw new DocumentError("a transition is a preset word or a fade object");
      }

      List<string> unknown = given.Keys.Except(keys).Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError($"a fade has no {string.Join(", ", unknown)}");
      }

      uint mask = mask_of(given.get("mask", ALL));
      int delay = number(given, "delay", sbyte.MinValue, sbyte.MaxValue, 0);
      int from = number(given, "from", CLEAR, FULL, CLEAR);
      int to = number(given, "to", CLEAR, FULL, FULL);
      object? color = given.get("color", BLACK);
      ScreenColors.number_of(color);
      return new PlanFade(mask, delay, from, to, color!);
   }

   /// <summary>How far backgrounds and sprites are after each call of the engine's fade.</summary>
   public List<(int background, int sprites)> frames(FadeStyle style)
   {
      (int step, int wait) = delay < 0 ? (style.step - delay, 0) : (style.step, delay);
      (int y, int background, int sprites) = (from, from, from);
      (int waited, int finished) = (wait, 0);
      (bool is_sprites_turn, bool is_finishing) = (false, false);
      List<(int, int)> made = [];

      while (made.Count < MAX_CALLS)
      {
         if (is_finishing)
         {
            made.Add((background, sprites));

            if (finished++ == style.finish_calls)
            {
               break;
            }

            continue;
         }

         if (!is_sprites_turn && waited < wait)
         {
            waited++;
            made.Add((background, sprites));
            continue;
         }

         waited = is_sprites_turn ? waited : 0;
         background = is_sprites_turn ? background : y;
         sprites = is_sprites_turn || !style.is_alternating ? y : sprites;
         is_sprites_turn = style.is_alternating && !is_sprites_turn;

         if (!is_sprites_turn)
         {
            is_finishing = y == to;
            y = y < to ? Math.Min(y + step, to) : Math.Max(y - step, to);
         }

         made.Add((background, sprites));
      }

      return made;
   }

   /// <summary>A color on its way to another one.</summary>
   /// <param name="from">The color.</param>
   /// <param name="to">Where it goes.</param>
   /// <param name="amount">How far, 0-16.</param>
   /// <param name="rounding">How it rounds.</param>
   public static int blend(int from, int to, int amount, string rounding = FadeStyle.FLOOR)
   {
      int channel(int a, int b)
      {
         int way = (b - a) * amount;
         return a + (rounding == FadeStyle.FLOOR ? (int)Math.Floor((double)way / FULL) : way / FULL);
      }

      (Color5 a, Color5 b) = (Color5.from_bgr555(from), Color5.from_bgr555(to));
      return new Color5(channel(a.r, b.r), channel(a.g, b.g), channel(a.b, b.b)).bgr555;
   }

   private static uint mask_of(object? value)
   {
      return value switch
      {
         string word => masks.TryGetValue(word, out uint mask) ? mask
            : throw new DocumentError($"mask: one of {string.Join(", ", masks.Keys)} or a number"),
         long number and >= 0 and <= uint.MaxValue => (uint)number,
         _ => throw new DocumentError("mask: a 32-bit bank mask (bits 0-15 BG, 16-31 OBJ)"),
      };
   }

   private static int number(JsonObject given, string key, int lowest, int highest, int missing)
   {
      return given.get(key, (long)missing) is long value && value >= lowest && value <= highest ? (int)value
         : throw new DocumentError($"{key}: {lowest}-{highest}");
   }
}
