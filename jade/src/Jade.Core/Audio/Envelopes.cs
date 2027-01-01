using Jade.Core.Compilers.Audio;
using Jade.Core.Json;

namespace Jade.Core.Audio;

/// <summary>How loud a held note is from frame to frame: the curve the instrument editor draws.</summary>
public static class Envelopes
{
   /// <summary>Frames shown after the note ends.</summary>
   public const int TAIL = 240;

   private const int SCALE_BITS = 8;
   private const int TONE_GOAL = 15;
   private const int TONE_SUSTAIN_BITS = 4;

   private enum Phase
   {
      attack,
      decay,
      sustain,
      release,
   }

   /// <summary>The curve of a voice.</summary>
   /// <param name="voice">The voice.</param>
   /// <param name="held">Frames the note is held.</param>
   /// <returns>The level of each frame, and the highest there can be.</returns>
   public static (List<int> levels, int highest) of(JsonObject voice, int held)
   {
      int number(string name) => (int)voice.integer(name, 0);
      (int attack, int decay, int sustain, int release) =
         (number("attack"), number("decay"), number("sustain"), number("release"));
      return AudioRules.TONE_KINDS.Contains(voice.text("kind") ?? "")
         ? (tone(attack, decay, sustain, release, held), TONE_GOAL)
         : (sample(attack, decay, sustain, release, held), byte.MaxValue);
   }

   /// <summary>The curve of a sample: attack adds, decay and release multiply.</summary>
   public static List<int> sample(int attack, int decay, int sustain, int release, int held, int tail = TAIL)
   {
      int level = Math.Min(attack, byte.MaxValue);
      Phase phase = attack >= byte.MaxValue ? Phase.decay : Phase.attack;
      List<int> levels = [level];

      for (int frame = 1; frame < held + tail && (level != 0 || frame == 1); frame++)
      {
         if (frame >= held)
         {
            level = (level * release) >> SCALE_BITS;
         }
         else if (phase == Phase.attack)
         {
            level = Math.Min(level + attack, byte.MaxValue);
            phase = level >= byte.MaxValue ? Phase.decay : phase;
         }
         else if (phase == Phase.decay)
         {
            level = (level * decay) >> SCALE_BITS;

            if (level <= sustain)
            {
               level = sustain;
               phase = Phase.sustain;
            }
         }

         levels.Add(level);
      }

      return levels;
   }

   /// <summary>The curve of a tone: a step every so many frames.</summary>
   public static List<int> tone(int attack, int decay, int sustain, int release, int held, int tail = TAIL)
   {
      int rest = (TONE_GOAL * sustain + TONE_GOAL) >> TONE_SUSTAIN_BITS;
      int level = attack != 0 ? 0 : TONE_GOAL;
      Phase phase = attack != 0 ? Phase.attack : Phase.decay;
      int counter = attack;

      if (phase == Phase.decay && decay == 0)
      {
         (level, phase) = (rest, Phase.sustain);
      }

      List<int> levels = [level];

      for (int frame = 1; frame < held + tail; frame++)
      {
         if (frame >= held)
         {
            counter = phase == Phase.release ? counter - 1 : release - 1;
            phase = Phase.release;

            if (release == 0)
            {
               level = 0;
            }
            else if (counter <= 0)
            {
               (level, counter) = (Math.Max(level - 1, 0), release);
            }

            levels.Add(level);

            if (level == 0)
            {
               break;
            }

            continue;
         }

         counter = phase == Phase.sustain ? counter : counter - 1;

         if (phase == Phase.attack && counter <= 0)
         {
            level++;
            counter = attack;

            if (level >= TONE_GOAL)
            {
               (level, phase, counter) = decay == 0 ? (rest, Phase.sustain, decay) : (TONE_GOAL, Phase.decay, decay);
            }
         }
         else if (phase == Phase.decay && counter <= 0)
         {
            level--;
            counter = decay;

            if (level <= rest)
            {
               (level, phase) = (rest, Phase.sustain);
            }
         }

         levels.Add(level);
      }

      return levels;
   }
}
