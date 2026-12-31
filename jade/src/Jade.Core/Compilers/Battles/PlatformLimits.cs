using Jade.Core.Json;

namespace Jade.Core.Compilers.Battles;

/// <summary>What the engine holds on a platform.</summary>
internal sealed record PlatformLimits
{
   /// <summary>The platform that counts when none is named: the strictest.</summary>
   public const string DEFAULT_PLATFORM = "gba";

   /// <summary>Most stats per creature.</summary>
   public int max_stats { get; init; } = 32;

   /// <summary>The largest creature record.</summary>
   public int max_record_bytes { get; init; } = 256;

   /// <summary>Most creatures of a party.</summary>
   public int max_party_size { get; init; } = 8;

   /// <summary>Most resources of a creature, hit points included.</summary>
   public int max_battler_resources { get; init; } = 8;

   /// <summary>Most resources of a move.</summary>
   public int max_move_resources { get; init; } = 4;

   /// <summary>Most passives of a species.</summary>
   public int max_passive_slots { get; init; } = 8;

   /// <summary>Most pockets of the bag.</summary>
   public int max_pockets { get; init; } = 16;

   /// <summary>Most places of the bag.</summary>
   public int max_bag_slots { get; init; } = 1024;

   /// <summary>The largest saved game.</summary>
   public int max_save_bytes { get; init; } = 262144;

   /// <summary>Most storage boxes.</summary>
   public int max_boxes { get; init; } = 32;

   /// <summary>Most places of all boxes.</summary>
   public int max_box_slots { get; init; } = 2048;

   /// <summary>Most bytes of all boxes.</summary>
   public int max_storage_bytes { get; init; } = 131072;

   /// <summary>Most creatures of a combination.</summary>
   public int max_combine_inputs { get; init; } = 8;

   /// <summary>Most places of a nursery.</summary>
   public int max_nursery_slots { get; init; } = 8;

   /// <summary>Most nurseries.</summary>
   public int max_nurseries { get; init; } = 8;

   /// <summary>Most lists of contacts.</summary>
   public int max_call_lists { get; init; } = 8;

   /// <summary>Most ways to call a contact.</summary>
   public int max_call_methods { get; init; } = 32;

   /// <summary>Most contacts.</summary>
   public int max_contacts { get; init; } = 512;

   private static readonly PlatformLimits handheld = new()
   {
      max_stats = 10, max_record_bytes = 100, max_party_size = 6, max_battler_resources = 4, max_move_resources = 2,
      max_passive_slots = 4, max_pockets = 8, max_bag_slots = 256, max_save_bytes = 65536, max_boxes = 16,
      max_box_slots = 512, max_storage_bytes = 36864, max_combine_inputs = 4, max_nursery_slots = 4,
      max_nurseries = 4, max_call_lists = 4, max_call_methods = 16, max_contacts = 128,
   };

   /// <summary>The platforms a build may name.</summary>
   public static readonly IReadOnlyList<string> PLATFORMS = ["desktop", "headless", "gba", "dreamcast", "default"];

   /// <summary>The limits of a platform, or of the strictest one for null.</summary>
   public static PlatformLimits of(string? platform)
   {
      string name = platform ?? DEFAULT_PLATFORM;
      return !PLATFORMS.Contains(name)
         ? throw new ManifestError($"unknown platform {JsonText.repr(name)} (platforms: " +
                                   $"{string.Join(", ", PLATFORMS)})")
         : name == DEFAULT_PLATFORM ? handheld : new PlatformLimits();
   }
}
