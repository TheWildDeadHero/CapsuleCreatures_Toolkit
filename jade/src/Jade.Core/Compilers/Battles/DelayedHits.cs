using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>A hit that lands some turns after its move.</summary>
/// <param name="name">Its name.</param>
/// <param name="at_use">What is taken when the move is used, a bit each.</param>
/// <param name="flags">Whether types and critical hits count, a bit each.</param>
/// <param name="accuracy">Its accuracy when it lands; 0: it always hits.</param>
/// <param name="missed">The number of the message of a miss.</param>
/// <param name="miss_message">That message.</param>
internal sealed record DelayedHit(string name, int at_use, int flags, int accuracy, int missed, string miss_message);

/// <summary>Checks the delayed hits.</summary>
internal static class DelayedHits
{
   /// <summary>What a hit may take when its move is used, by bit.</summary>
   public static readonly IReadOnlyList<string> AT_USE = ["stats", "stages", "level", "types", "target_defense"];

   /// <summary>What may count when it lands, by bit; both do where nothing is said.</summary>
   public static readonly IReadOnlyList<string> HIT_FLAGS = ["typed", "crit"];

   /// <summary>The message of a miss where nothing is said.</summary>
   public const string DEFAULT_MISS_MESSAGE = "missed";

   private static readonly HashSet<string> keys = ["name", "at_use", "typed", "crit", "accuracy", "miss_message"];

   /// <summary>Checks the records.</summary>
   public static List<DelayedHit> compile(object? value, string where, IReadOnlyList<string?> messages)
   {
      if (value is null)
      {
         return [];
      }

      if (value is not JsonArray { Count: <= NONE8 } entries)
      {
         throw new ManifestError($"{where}: delayed_hits must be a list of at most {NONE8} records");
      }

      List<DelayedHit> hits = [];

      for (int i = 0; i < entries.Count; i++)
      {
         string place = $"{where}: delayed_hits[{i}]";
         hits.Add(hit(check_keys(entries[i], keys, place), hits, place, messages));
      }

      return hits;
   }

   /// <summary>The engine's table.</summary>
   public static List<string> write(IReadOnlyList<DelayedHit> hits)
   {
      List<string> rows = hits.Select(hit => $"    {{0x{hit.at_use:X2}, 0x{hit.flags:X2}, {hit.accuracy}, " +
                                             $"{hit.missed}}},   // {hit.name}").ToList();
      return ["const DelayedHitData kDelayedHits[] = {", .. rows.Count > 0 ? rows : ["    {0, 0, 0, 0xFF},"], "};"];
   }

   private static DelayedHit hit(JsonObject entry, List<DelayedHit> others, string place,
                                 IReadOnlyList<string?> messages)
   {
      if (entry.get("name") is not string { Length: > 0 } name || others.Any(other => other.name == name))
      {
         throw new ManifestError($"{place}: needs a name of its own");
      }

      if (entry.get("at_use", new JsonArray(AT_USE)) is not JsonArray at_use ||
          at_use.Any(part => position(AT_USE, part) < 0) || at_use.Distinct().Count() != at_use.Count)
      {
         throw new ManifestError($"{place}.at_use: a list of {string.Join(", ", AT_USE)} (each once)");
      }

      int flags = HIT_FLAGS.Select((key, bit) => flag(entry, key, true, place) ? 1 << bit : 0).Sum();
      int accuracy = integer(entry.get("accuracy", 0L), 0, PERCENT, $"{place}.accuracy");

      if (entry.get("miss_message", DEFAULT_MISS_MESSAGE) is not string miss)
      {
         throw new ManifestError($"{place}.miss_message: an engine message key");
      }

      int missed = position(messages, miss);
      return missed >= 0
         ? new DelayedHit(name, at_use.Sum(part => 1 << position(AT_USE, part)), flags, accuracy, missed, miss)
         : throw new ManifestError($"{place}.miss_message: {quote(miss)} is not one of the battle's messages");
   }
}
