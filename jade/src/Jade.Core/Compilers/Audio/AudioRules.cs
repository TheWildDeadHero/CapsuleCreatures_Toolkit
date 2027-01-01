using System.Numerics;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Audio;

/// <summary>The limits of an audio manifest and the names it uses.</summary>
public static class AudioRules
{
   /// <summary>The manifest's schema.</summary>
   public const string SCHEMA = "capsule.audio/1";

   /// <summary>Mixing rate unless told otherwise.</summary>
   public const int DEFAULT_RATE = 13379;

   /// <summary>Mixed channels unless told otherwise.</summary>
   public const int DEFAULT_CHANNELS = 5;

   /// <summary>Most mixed channels.</summary>
   public const int MAX_CHANNELS = 12;

   /// <summary>The mixer's volume unless told otherwise.</summary>
   public const int DEFAULT_MASTER_VOLUME = 12;

   /// <summary>The mixer's largest volume.</summary>
   public const int MAX_MASTER_VOLUME = 15;

   /// <summary>Bits of the sound output unless told otherwise.</summary>
   public const int DEFAULT_DAC_BITS = 8;

   /// <summary>Fewest bits of the sound output.</summary>
   public const int MIN_DAC_BITS = 6;

   /// <summary>Most bits of the sound output.</summary>
   public const int MAX_DAC_BITS = 9;

   /// <summary>Most players.</summary>
   public const int MAX_PLAYERS = 8;

   /// <summary>Most tracks of all players together.</summary>
   public const int MAX_ALL_TRACKS = 40;

   /// <summary>Tracks the clip players use.</summary>
   public const int CLIP_TRACKS = 4;

   /// <summary>Voices of an instrument set.</summary>
   public const int SET_VOICES = 128;

   /// <summary>Digits of a wave.</summary>
   public const int WAVE_DIGITS = 32;

   /// <summary>Keys of a key map.</summary>
   public const int KEYS = 128;

   /// <summary>The key a sound plays at its own speed with.</summary>
   public const int DEFAULT_KEY = 60;

   /// <summary>Largest priority of a song.</summary>
   public const int MAX_PRIORITY = 255;

   /// <summary>Largest echo.</summary>
   public const int MAX_REVERB = 127;

   /// <summary>Largest attack, decay and release of a tone.</summary>
   public const int TONE_ENVELOPE_MAX = 7;

   /// <summary>Largest sustain of a tone.</summary>
   public const int TONE_SUSTAIN_MAX = 15;

   /// <summary>Largest duty of a square tone.</summary>
   public const int MAX_DUTY = 3;

   /// <summary>Largest length of a tone.</summary>
   public const int MAX_TONE_LENGTH = 63;

   /// <summary>Largest period of a noise.</summary>
   public const int MAX_NOISE_PERIOD = 1;

   /// <summary>Mixing rates.</summary>
   public static readonly IReadOnlyList<int> RATES =
      [5734, 7884, 10512, 13379, 15768, 18157, 21024, 26758, 31536, 36314, 40137, 42048];

   /// <summary>Formats of samples.</summary>
   public static readonly IReadOnlyList<string> SAMPLE_FORMATS = [ConvertedSample.PLAIN, ConvertedSample.COMPRESSED];

   /// <summary>Kinds of voices, in the order of the engine's numbers.</summary>
   public static readonly IReadOnlyList<string> VOICE_KINDS =
      ["none", "sample", "square_sweep", "square", "wave", "noise", "split", "drums"];

   /// <summary>Kinds of voices that are made by the tone channels.</summary>
   public static readonly IReadOnlyList<string> TONE_KINDS = ["square_sweep", "square", "wave", "noise"];

   /// <summary>The manifest's sections and the kind of key each holds.</summary>
   public static readonly IReadOnlyList<(string section, string kind)> SECTIONS =
   [
      ("samples", "sample"), ("waves", "wave"), ("keymaps", "keymap"), ("voice_banks", "bank"),
      ("instrument_sets", "instruments"), ("songs", "song"), ("clips", "clip"),
   ];

   /// <summary>The number in a value: a truth value counts as 0 or 1, as in the engine's tools.</summary>
   public static BigInteger? whole(object? value)
   {
      return value is long or bool or BigInteger ? PythonValues.whole(value) : null;
   }

   /// <summary>The place of a rate in the list, or -1.</summary>
   public static int rate_index(object? rate)
   {
      return Enumerable.Range(0, RATES.Count).FirstOrDefault(i => JsonValues.same(rate, (long)RATES[i]), -1);
   }
}
