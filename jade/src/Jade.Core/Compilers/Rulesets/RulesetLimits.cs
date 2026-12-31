namespace Jade.Core.Compilers.Rulesets;

/// <summary>Numbers of the engine the rulesets are held to.</summary>
internal static class RulesetLimits
{
   /// <summary>Largest value of 16 bits.</summary>
   public const long U16_MAX = 0xFFFF;

   /// <summary>Largest value of 8 bits.</summary>
   public const long BYTE_MAX = 0xFF;

   /// <summary>The lowest and highest stage a battle may have.</summary>
   public const int STAGE_LIMIT = 15;

   /// <summary>The number that stands for "no stage".</summary>
   public const long NO_STAGE = 0xFF;

   /// <summary>Most types a creature has.</summary>
   public const int MAX_TYPES_PER = 3;

   /// <summary>x1 as a multiplier with 8 bits after the point.</summary>
   public const long Q8_ONE = 256;

   /// <summary>Bits after the point of such a multiplier.</summary>
   public const int Q8_SHIFT = 8;

   /// <summary>Largest shift.</summary>
   public const int SHIFT_MAX = 31;

   /// <summary>Most doublings of pow2().</summary>
   public const int POW2_MAX_UP = 8;

   /// <summary>Most halvings of pow2().</summary>
   public const int POW2_MAX_DOWN = 16;

   /// <summary>Different values of one draw.</summary>
   public const long DRAW_SPAN = 1 << 16;

   /// <summary>Most points of a ruleset.</summary>
   public const int MAX_POINTS = 16;

   /// <summary>Most sources of a point.</summary>
   public const int MAX_POINT_SOURCES = 8;

   /// <summary>Largest fee or value of a combination.</summary>
   public const long COMBINE_VALUE_MAX = (1 << 24) - 1;

   /// <summary>Most combination methods.</summary>
   public const int MAX_COMBINE_METHODS = 16;

   /// <summary>Most creatures of a combination.</summary>
   public const int MAX_COMBINE_COUNT = 8;

   /// <summary>Creatures of a pair.</summary>
   public const int PAIR_COUNT = 2;

   /// <summary>Most places of a nursery.</summary>
   public const int MAX_NURSERY_SLOTS = 8;

   /// <summary>Largest scale of an encounter rate.</summary>
   public const long MAX_RATE_SCALE = 4096;

   /// <summary>Highest encounter method.</summary>
   public const long MAX_ENCOUNTER_METHOD = 15;

   /// <summary>A percentage's highest value.</summary>
   public const long PERCENT_MAX = 100;
}
