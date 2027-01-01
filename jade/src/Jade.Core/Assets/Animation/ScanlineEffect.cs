using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Engine;
using Jade.Core.Json;

namespace Jade.Core.Assets.Animation;

/// <summary>An effect that writes another value to a screen register on every line.</summary>
public sealed record ScanlineEffect
{
   /// <summary>The registers and what they do.</summary>
   public static readonly OrderedDictionary<string, string> REGISTERS = new()
   {
      ["bg_x"] = "Layer A x scroll (BGnHOFS)", ["bg_y"] = "Layer A y scroll (BGnVOFS)",
      ["win0_h"] = "Window 0 edges (WIN0H: left << 8 | right)",
      ["blend"] = "Blend weights (BLDALPHA: eva | evb << 8)",
   };

   /// <summary>Where a table's values come from.</summary>
   public static readonly OrderedDictionary<string, string> SOURCES = new()
   {
      [WAVE] = "Wave (the engine's start_wave)", [RAMP] = "Weight ramp", [DIAMOND] = "Growing diamond",
   };

   /// <summary>Lines of a table: the screen's and one that is read but not shown.</summary>
   public static readonly int LINES = constant("kScreenHeight", ScreenPicture.HEIGHT) + 1;

   /// <summary>Largest weight of a blend.</summary>
   public static readonly int BLEND_MAX = constant("kBlendMax", 16);

   /// <summary>Bits before a value's second half.</summary>
   public static readonly int HIGH_SHIFT = constant("kWindowLineShift", 8);

   /// <summary>A value's first half.</summary>
   public const int LOW_MASK = 0xFF;

   /// <summary>Pixels of a layer each way.</summary>
   public const int LAYER_SIZE = 256;

   /// <summary>The name of the wave.</summary>
   public const string WAVE = "wave";

   /// <summary>The name of the weights' ramp.</summary>
   public const string RAMP = "ramp";

   /// <summary>The name of the diamond.</summary>
   public const string DIAMOND = "diamond";

   private const string HEADER = "capsule/hal/video.h";
   private const int SAMPLES = 256;
   private const int SINE_SCALE = 256;
   private const int SINE_TO_Q8 = 6;
   private const int HALF = 2;

   private static readonly (byte, byte, byte) dark_check = (48, 48, 112);
   private static readonly (byte, byte, byte) light_check = (80, 80, 160);
   private static readonly (byte, byte, byte) green_stripe = (24, 176, 72);
   private static readonly (byte, byte, byte) grey_stripe = (56, 144, 88);

   /// <summary>The register, a key of <see cref="REGISTERS"/>.</summary>
   public string register { get; init; } = "bg_x";

   /// <summary>The source, a key of <see cref="SOURCES"/>.</summary>
   public string source { get; init; } = WAVE;

   /// <summary>The wave's first line.</summary>
   public int start_line { get; init; }

   /// <summary>The line after its last.</summary>
   public int end_line { get; init; } = LINES - 1;

   /// <summary>Waves on 256 lines.</summary>
   public int frequency { get; init; } = 4;

   /// <summary>The wave's height.</summary>
   public int amplitude { get; init; } = 6;

   /// <summary>Frames the wave stands before it moves on.</summary>
   public int delay { get; init; } = 1;

   /// <summary>Added to every value of the wave.</summary>
   public int start { get; init; }

   /// <summary>Lines of a ramp.</summary>
   public int period { get; init; } = 17;

   /// <summary>Lines the ramp moves a frame.</summary>
   public int speed { get; init; } = 1;

   /// <summary>The diamond's first radius.</summary>
   public int radius { get; init; } = 20;

   /// <summary>What its radius grows a frame.</summary>
   public int growth { get; init; } = 1;

   /// <summary>The source a register is used with most.</summary>
   public static string usual_source(string register)
   {
      return register switch
      {
         "win0_h" => DIAMOND,
         "blend" => RAMP,
         _ => WAVE,
      };
   }

   /// <summary>What is wrong with the settings.</summary>
   public List<string> problems()
   {
      List<string> found = [];

      if (!REGISTERS.ContainsKey(register))
      {
         found.Add($"unknown register {JsonText.repr(register)}");
      }

      if (!SOURCES.ContainsKey(source))
      {
         found.Add($"unknown source {JsonText.repr(source)}");
      }

      if (source == WAVE && frequency < 1)
      {
         found.Add("the wave's frequency is 1 or more");
      }

      if (source == WAVE && (start_line < 0 || start_line > end_line || end_line > LINES))
      {
         found.Add($"the wave's lines must keep 0 <= start <= end <= {LINES}");
      }

      if (source == RAMP && period < 1)
      {
         found.Add("the ramp's period is 1 or more");
      }

      return found;
   }

   /// <summary>The values of each line on each frame.</summary>
   public List<int[]> tables(int frames)
   {
      return source switch
      {
         WAVE => wave_tables(frames),
         RAMP => Enumerable.Range(0, frames).Select(frame => table(y => ramp(y + frame * speed))).ToList(),
         _ => Enumerable.Range(0, frames).Select(frame => table(y => diamond(y, radius + frame * growth))).ToList(),
      };
   }

   /// <summary>The screen with a table's values: layer A before a chequered layer B.</summary>
   public static PixelImage draw(string register, IReadOnlyList<int> table)
   {
      PixelImage image = new(ScreenPicture.WIDTH, ScreenPicture.HEIGHT);

      for (int i = 0; i < image.count; i++)
      {
         (int x, int y) = (i % image.w, i / image.w);
         int value = table[y];
         (byte, byte, byte) back = layer_b(x, y);
         (byte, byte, byte)? front = register switch
         {
            "bg_x" => layer_a(x + (short)value, y),
            "bg_y" => layer_a(x, y + (short)value),
            _ => layer_a(x, y),
         };
         (int high, int low) = (value >> HIGH_SHIFT, value & LOW_MASK);
         image.set(i, front is not (byte, byte, byte) shown ? back
                      : register == "win0_h" ? x >= high && x < low ? shown : back
                      : register == "blend" ? blend(shown, back, low, high) : shown);
      }

      return image;
   }

   private static int constant(string name, int missing) => (int)EngineFolder.header_constant(HEADER, name, missing);

   private static int[] table(Func<int, int> value) => Enumerable.Range(0, LINES).Select(value).ToArray();

   private static int modulo(int value, int by) => (value % by + by) % by;

   private List<int[]> wave_tables(int frames)
   {
      int[] samples = Enumerable.Range(0, SAMPLES).Select(i =>
      {
         int sine = AffineMath.sine((byte)(i * frequency) << AffineMath.ROTATION_SHIFT) >> SINE_TO_Q8;
         return modulo(sine * amplitude / SINE_SCALE, AffineMath.WORD_VALUES);
      }).ToArray();
      int length = SAMPLES / frequency;
      int offset = 0;
      int wait = delay;
      List<int[]> made = [];

      for (int frame = 0; frame < frames; frame++)
      {
         int first = offset;

         // A line past the samples reads 0.
         made.Add(table(y => y < start_line || y >= end_line ? 0
            : modulo((first + y - start_line is int k && k < SAMPLES ? samples[k] : 0) + start,
                     AffineMath.WORD_VALUES)));

         if (wait != 0)
         {
            wait--;
            continue;
         }

         wait = delay;
         offset = offset + 1 == length ? 0 : offset + 1;
      }

      return made;
   }

   private int ramp(int line)
   {
      int weight = Math.Min(modulo(line, Math.Max(1, period)), BLEND_MAX);
      return weight | (BLEND_MAX - weight) << HIGH_SHIFT;
   }

   private static int diamond(int line, int radius)
   {
      const int MIDDLE = ScreenPicture.WIDTH / HALF;
      int half = Math.Max(0, radius - Math.Abs(line - ScreenPicture.HEIGHT / HALF));
      return half == 0 ? 0 : (MIDDLE - half) << HIGH_SHIFT | (MIDDLE + half);
   }

   private static (byte, byte, byte)? layer_a(int x, int y)
   {
      const int OUTER = 40;
      const int INNER = 28;
      const int BAR = 6;
      const int STRIPE = 8;
      const int STRIPES = 4;
      (x, y) = (modulo(x, LAYER_SIZE), modulo(y, LAYER_SIZE));
      (int dx, int dy) = (x - ScreenPicture.WIDTH / HALF, y - ScreenPicture.HEIGHT / HALF);
      int distance = dx * dx + dy * dy;

      if (distance is >= INNER * INNER and < OUTER * OUTER)
      {
         return (248, 216, 64);
      }

      if (Math.Abs(dy) < BAR)
      {
         return (240, 96, 64);
      }

      int stripe = x / STRIPE % STRIPES;
      return stripe == 0 ? green_stripe : stripe == HALF ? grey_stripe : null;
   }

   private static (byte, byte, byte) layer_b(int x, int y)
   {
      const int CHECK = 8;
      return (x / CHECK + y / CHECK) % HALF == 0 ? dark_check : light_check;
   }

   private static (byte, byte, byte) blend((byte r, byte g, byte b) front, (byte r, byte g, byte b) back, int first,
                                           int second)
   {
      byte mixed(int a, int b)
      {
         return (byte)Math.Clamp((a * Math.Min(first, BLEND_MAX) + b * Math.Min(second, BLEND_MAX)) / BLEND_MAX, 0,
                                 byte.MaxValue);
      }

      return (mixed(front.r, back.r), mixed(front.g, back.g), mixed(front.b, back.b));
   }
}
