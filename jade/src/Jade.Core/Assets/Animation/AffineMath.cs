namespace Jade.Core.Assets.Animation;

/// <summary>The matrix a sprite is drawn with, in 256ths.</summary>
/// <param name="pa">The change of the picture's x for a step right.</param>
/// <param name="pb">The change of the picture's x for a step down.</param>
/// <param name="pc">The change of the picture's y for a step right.</param>
/// <param name="pd">The change of the picture's y for a step down.</param>
public readonly record struct AffineMatrix(int pa, int pb, int pc, int pd);

/// <summary>The engine's whole-number arithmetic for scaling and turning.</summary>
public static class AffineMath
{
   /// <summary>Scale 1.0.</summary>
   public const int SCALE_ONE = 0x100;

   /// <summary>Bits of a turn's low byte, which steps of an animation leave out.</summary>
   public const int ROTATION_SHIFT = 8;

   /// <summary>Different values of 16 bits.</summary>
   public const int WORD_VALUES = 0x10000;

   private const int SINE_BITS = 14;
   private const int QUARTER_STEPS = 64;
   private const int QUARTER_TURN = 0x4000;
   private const int NEGATIVE_QUADRANT = 2;
   private const int ONE_SQUARED = 0x10000;

   /// <summary>The engine's table: a quarter of a sine in 65 steps.</summary>
   private static readonly int[] quarter_sine = Enumerable.Range(0, QUARTER_STEPS + 1).Select(
      i => (int)Math.Round((1 << SINE_BITS) * Math.Sin(Math.PI / NEGATIVE_QUADRANT * i / QUARTER_STEPS))).ToArray();

   /// <summary>The sine of an angle (65536 is a turn), in 16384ths.</summary>
   public static int sine(int angle)
   {
      int step = (angle & (WORD_VALUES - 1)) >> ROTATION_SHIFT;
      int quadrant = step / QUARTER_STEPS;
      int place = step % QUARTER_STEPS;
      int value = quarter_sine[quadrant % NEGATIVE_QUADRANT != 0 ? QUARTER_STEPS - place : place];
      return quadrant >= NEGATIVE_QUADRANT ? -value : value;
   }

   /// <summary>The matrix for two inverse scales and an angle.</summary>
   public static AffineMatrix matrix(int x_inverse, int y_inverse, int angle)
   {
      (int sin, int cos) = (sine(angle), sine(angle + QUARTER_TURN));
      return new AffineMatrix((short)((x_inverse * cos) >> SINE_BITS), (short)((-x_inverse * sin) >> SINE_BITS),
                              (short)((y_inverse * sin) >> SINE_BITS), (short)((y_inverse * cos) >> SINE_BITS));
   }

   /// <summary>One over a scale; a scale of 0 gives 0.</summary>
   public static int inverse(int scale) => scale == 0 ? 0 : (short)(ONE_SQUARED / scale);
}
