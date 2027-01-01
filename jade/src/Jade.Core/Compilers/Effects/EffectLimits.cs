namespace Jade.Core.Compilers.Effects;

/// <summary>The limits of the effect machine.</summary>
internal static class EffectLimits
{
   /// <summary>Places of the operand stack.</summary>
   public const int STACK = 16;

   /// <summary>Locals of a program with the subs it calls.</summary>
   public const int LOCALS = 8;

   /// <summary>How deep subs call each other.</summary>
   public const int CALL_DEPTH = 4;

   /// <summary>How deep hooks run inside each other.</summary>
   public const int HOOK_DEPTH = 4;

   /// <summary>Most events of a hook's program.</summary>
   public const int HOOK_EVENTS = 32;

   /// <summary>Most events between two yields.</summary>
   public const int STEP_EVENTS = 128;

   /// <summary>Most rounds of a repeat.</summary>
   public const int MAX_REPEAT = 16;

   /// <summary>Most types a creature is given.</summary>
   public const int MAX_ACTION_ARGUMENTS = 3;

   /// <summary>Most creatures of a battle.</summary>
   public const int MAX_BATTLERS = 24;

   /// <summary>Most positions of a battle.</summary>
   public const int MAX_POSITIONS = 6;

   /// <summary>Most sides of a battle.</summary>
   public const int MAX_SIDES = 4;

   /// <summary>Most parties of a battle.</summary>
   public const int MAX_PARTIES = 6;

   /// <summary>Most choices of a pick.</summary>
   public const int MAX_PICK = 8;

   /// <summary>Most conditions with a counter.</summary>
   public const int MAX_COUNTERS = 8;

   /// <summary>Most conditions with a word.</summary>
   public const int MAX_WORDS = 4;

   /// <summary>Most tags.</summary>
   public const int MAX_TAGS = 16;

   /// <summary>The number of no text.</summary>
   public const int NO_TEXT = 0xFFFF;

   /// <summary>The highest number that fits a byte.</summary>
   public const int MAX_ID8 = 0xFF;

   /// <summary>The highest number that fits two bytes, beside none.</summary>
   public const int MAX_ID16 = 0xFFFE;

   /// <summary>The highest number of two bytes.</summary>
   public const int U16_MAX = 0xFFFF;

   /// <summary>Most bytes of a program.</summary>
   public const int MAX_PROGRAM_BYTES = 0xFFFF;

   /// <summary>One, in 256ths.</summary>
   public const int Q8_ONE = 256;

   /// <summary>The bits of 256ths.</summary>
   public const int Q8_SHIFT = 8;

   /// <summary>The highest shift.</summary>
   public const int MAX_SHIFT = 31;

   /// <summary>The highest number of a way creatures are met, a step effect or a way of combining.</summary>
   public const int MAX_NIBBLE = 15;

   /// <summary>Most creatures of a combination.</summary>
   public const int MAX_COMBINE_INPUTS = 8;

   /// <summary>Most values an inherit_pick takes.</summary>
   public const int MAX_INHERIT_PICK = 32;

   /// <summary>The highest number of a stage.</summary>
   public const int MAX_STAGE_ID = 63;
}
