namespace Jade.Core.Compilers.Audio.Midi;

/// <summary>Turns a MIDI file's speed into the player's.</summary>
internal static class MidiTempo
{
   private const long MICROSECONDS_PER_MINUTE = 60_000_000;
   private const long MANTISSA_LIMIT = 1L << 24;

   /// <summary>
   /// Beats per minute, a half rounded up. The quotient is rounded to a float's 24 bits first, a half to even, as the
   /// format's own tools did.
   /// </summary>
   /// <param name="microseconds">Of a quarter note.</param>
   public static long beats_per_minute(long microseconds)
   {
      if (microseconds == 0)
      {
         throw new ManifestError($"Fraction({MICROSECONDS_PER_MINUTE}, 0)");
      }

      // The quotient times 2^shift has 24 bits.
      long over = MICROSECONDS_PER_MINUTE;
      long under = microseconds;
      int shift = 0;

      while (over / under < MANTISSA_LIMIT / 2)
      {
         over <<= 1;
         shift++;
      }

      while (over / under >= MANTISSA_LIMIT)
      {
         under <<= 1;
         shift--;
      }

      (long whole, long rest) = Math.DivRem(over, under);

      if (rest * 2 > under || (rest * 2 == under && (whole & 1) != 0))
      {
         whole++;
      }

      return shift > 0 ? (whole + (1L << (shift - 1))) >> shift : whole << -shift;
   }
}
