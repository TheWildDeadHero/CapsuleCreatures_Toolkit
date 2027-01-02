using System.Collections.Concurrent;
using Jade.Core.Json;
using Jade.Core.Packages;

namespace Jade.Core.Compilers.Battles;

/// <summary>What the engine holds on a platform: what its target packages say, and the numbers here for one without a
/// package.</summary>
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

   /// <summary>The platforms a build may name.</summary>
   public static readonly IReadOnlyList<string> PLATFORMS = ["desktop", "headless", "gba", "dreamcast", "default"];

   private static readonly ConcurrentDictionary<string, PlatformLimits> known = new();

   /// <summary>The limits of a platform, or of the strictest one for null.</summary>
   public static PlatformLimits of(string? platform)
   {
      string name = platform ?? DEFAULT_PLATFORM;
      return !PLATFORMS.Contains(name)
         ? throw new ManifestError($"unknown platform {JsonText.repr(name)} (platforms: " +
                                   $"{string.Join(", ", PLATFORMS)})")
         : known.GetOrAdd(name, read);
   }

   private static PlatformLimits read(string platform)
   {
      // The engine's own test build is no target, so no package describes it.
      if (!TargetPackages.has(platform))
      {
         return new PlatformLimits();
      }

      int limit(string key) => TargetPackages.limit(platform, key);

      return new PlatformLimits
      {
         max_stats = limit(nameof(max_stats)),
         max_record_bytes = limit(nameof(max_record_bytes)),
         max_party_size = limit(nameof(max_party_size)),
         max_battler_resources = limit(nameof(max_battler_resources)),
         max_move_resources = limit(nameof(max_move_resources)),
         max_passive_slots = limit(nameof(max_passive_slots)),
         max_pockets = limit(nameof(max_pockets)),
         max_bag_slots = limit(nameof(max_bag_slots)),
         max_save_bytes = limit(nameof(max_save_bytes)),
         max_boxes = limit(nameof(max_boxes)),
         max_box_slots = limit(nameof(max_box_slots)),
         max_storage_bytes = limit(nameof(max_storage_bytes)),
         max_combine_inputs = limit(nameof(max_combine_inputs)),
         max_nursery_slots = limit(nameof(max_nursery_slots)),
         max_nurseries = limit(nameof(max_nurseries)),
         max_call_lists = limit(nameof(max_call_lists)),
         max_call_methods = limit(nameof(max_call_methods)),
         max_contacts = limit(nameof(max_contacts)),
      };
   }
}
