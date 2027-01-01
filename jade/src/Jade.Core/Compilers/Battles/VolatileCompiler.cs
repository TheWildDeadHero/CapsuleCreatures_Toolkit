using System.Numerics;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Checks the conditions of creatures, sides and the field.</summary>
internal sealed class VolatileCompiler(string where, BattleTexts texts, IReadOnlyList<string> move_flags,
                                       IReadOnlyList<string?> messages)
{
   /// <summary>Most conditions of a creature.</summary>
   public const int MAX_VOLATILES = 32;

   /// <summary>Most of them that count.</summary>
   public const int MAX_COUNTERS = 8;

   /// <summary>Most of them with a word.</summary>
   public const int MAX_WORDS = 4;

   /// <summary>Most of them bound to who caused them.</summary>
   public const int MAX_BOUND = 4;

   /// <summary>Most conditions of a side.</summary>
   public const int MAX_SIDE_CONDITIONS = 16;

   /// <summary>Most conditions of the field.</summary>
   public const int MAX_FIELD_CONDITIONS = 16;

   /// <summary>The highest cap of a chain.</summary>
   public const int MAX_CHAIN_CAP = 8;

   /// <summary>The flag of a condition that ends with the turn.</summary>
   public const int LASTS_A_TURN = 1;

   /// <summary>The flag of a condition that is passed on.</summary>
   public const int PASSES = 8;

   /// <summary>The flag of a condition the display shows.</summary>
   public const int SHOWN = 16;

   /// <summary>The flag of a condition bound to who caused it.</summary>
   public const int BOUND = 32;

   /// <summary>What ends a condition, with its flag.</summary>
   public static readonly OrderedDictionary<string, int> CLEARS_ON = new() { ["switch_out"] = 2, ["faint"] = 4 };

   /// <summary>The words for how long a condition lasts.</summary>
   public static readonly IReadOnlyList<string> DURATIONS = ["turn", UNTIL_SWITCH];

   /// <summary>When a condition's turns count.</summary>
   public static readonly IReadOnlyList<string> COUNTS = ["before_move", "end_of_turn"];

   /// <summary>What a condition can be bound to.</summary>
   public static readonly IReadOnlyList<string> BOUND_TO = ["source"];

   private const string UNTIL_SWITCH = "until_switch";
   private const int LOWEST_CHAIN = 2;

   private static readonly HashSet<string> volatile_keys =
   [
      "name", "duration", "counts", "counter", "word", "clears_on", "passes", "skip", "chain", "texts", "hud", "tags",
      "bound_to",
   ];

   private static readonly HashSet<string> chain_keys = ["den", "cap", "kept_by"];
   private static readonly HashSet<string> side_keys = ["name", "turns", "layers", "texts", "tags"];
   private static readonly HashSet<string> field_keys = ["name", "turns", "texts", "tags"];
   private int counters;
   private int words;
   private int sources;

   /// <summary>Checks the conditions of creatures.</summary>
   public List<VolatileInfo> compile(object? value)
   {
      if (value is not JsonArray { Count: <= MAX_VOLATILES } entries)
      {
         throw new ManifestError($"{where}: volatiles must be a list of at most {MAX_VOLATILES} records");
      }

      List<VolatileInfo> found = [];

      for (int i = 0; i < entries.Count; i++)
      {
         string place = $"{where}: volatiles[{i}]";
         JsonObject entry = check_keys(entries[i], volatile_keys, place);

         if (entry.get("name") is not string name || found.Any(other => other.source_name == name))
         {
            throw new ManifestError($"{place}: needs a name of its own");
         }

         found.Add(one(entry, name, place));
      }

      return found;
   }

   /// <summary>Checks the conditions of sides.</summary>
   public List<SideConditionInfo> compile_sides(object? value)
   {
      JsonArray entries = list(value, "side_conditions", MAX_SIDE_CONDITIONS);
      return distinct(entries.Select((one, i) =>
      {
         string place = $"{where}: side_conditions[{i}]";
         JsonObject entry = check_keys(one, side_keys, place);
         return new SideConditionInfo
         {
            name = texts.text(entry.get("name"), $"{place}.name"), source_name = (string)entry["name"]!,
            turns = integer(entry.get("turns", 0L), 0, U8_MAX, $"{place}.turns"),
            layers = integer(entry.get("layers", 1L), 1, U8_MAX, $"{place}.layers"), texts = texts_of(entry, place),
            tags = name_list(entry.get("tags", new JsonArray()), $"{place}.tags"),
         };
      }).ToList(), "side_conditions");
   }

   /// <summary>Checks the conditions of the field.</summary>
   public List<FieldConditionInfo> compile_fields(object? value)
   {
      JsonArray entries = list(value, "field_conditions", MAX_FIELD_CONDITIONS);
      return distinct(entries.Select((one, i) =>
      {
         string place = $"{where}: field_conditions[{i}]";
         JsonObject entry = check_keys(one, field_keys, place);
         return new FieldConditionInfo
         {
            name = texts.text(entry.get("name"), $"{place}.name"), source_name = (string)entry["name"]!,
            turns = integer(entry.get("turns", 0L), 0, U8_MAX, $"{place}.turns"), texts = texts_of(entry, place),
            tags = name_list(entry.get("tags", new JsonArray()), $"{place}.tags"),
         };
      }).ToList(), "field_conditions");
   }

   private VolatileInfo one(JsonObject entry, string name, string place)
   {
      object? duration = entry.get("duration", UNTIL_SWITCH);
      (int, int)? rolled = rolled_of(duration, place);
      int counts = position(COUNTS, entry.get("counts", COUNTS[0]));

      if (counts < 0 || (entry.ContainsKey("counts") && rolled is null))
      {
         throw new ManifestError($"{place}.counts: {string.Join(" or ", COUNTS)}, for a [min, max] duration");
      }

      ChainInfo? chain = chain_of(entry.get("chain"), place);

      if (chain is not null && rolled is not null)
      {
         throw new ManifestError($"{place}: a chain and a [min, max] duration would share its counter");
      }

      if (chain is not null && duration is not UNTIL_SWITCH)
      {
         throw new ManifestError($"{place}: a chain's volatile stays on (duration until_switch): its handlers count " +
                                 "and reset the chain while it is on");
      }

      int counter = is_true(entry.get("counter")) || rolled is not null || chain is not null ? counters++ : NONE8;
      int word = is_true(entry.get("word")) ? words++ : NONE8;

      if (counters > MAX_COUNTERS || words > MAX_WORDS)
      {
         throw new ManifestError($"{place}: at most {MAX_COUNTERS} volatile counters and {MAX_WORDS} words in all");
      }

      int source = source_of(entry.get("bound_to"), place);
      int flags = (duration is "turn" ? LASTS_A_TURN : 0) | (source != NONE8 ? BOUND : 0) |
         cleared_by(entry, place) | (is_true(entry.get("passes")) ? PASSES : 0) |
         (is_true(entry.get("hud")) ? SHOWN : 0);
      (int, int)? skip = skip_of(entry.get("skip", false), place);
      OrderedDictionary<string, ConditionText> own = texts_of(entry, place);

      if (skip is not null && !own.ContainsKey(ConditionCompiler.SKIP))
      {
         throw new ManifestError($"{place}.texts: a lost turn needs a skip text");
      }

      return new VolatileInfo
      {
         name = texts.text(name, $"{place}.name"), source_name = name, counter = counter, word = word, source = source,
         flags = flags, texts = own, tags = name_list(entry.get("tags", new JsonArray()), $"{place}.tags"),
         rolled = rolled, counts_before_move = counts == 0, skip = skip, chain = chain,
      };
   }

   private static (int, int)? rolled_of(object? duration, string place)
   {
      if (duration is not JsonArray range)
      {
         return position(DURATIONS, duration) >= 0
            ? null
            : throw new ManifestError($"{place}.duration: [min, max], \"turn\" or \"until_switch\"");
      }

      int low = integer(range.Count > 0 ? range[0] : null, 0, U8_MAX, $"{place}.duration");
      int high = integer(range.Count > 1 ? range[1] : null, low, U8_MAX, $"{place}.duration");
      return range.Count == PAIR ? (low, high) : throw new ManifestError($"{place}.duration: [min, max]");
   }

   private ChainInfo? chain_of(object? value, string place)
   {
      if (value is null)
      {
         return null;
      }

      JsonObject given = check_keys(value, chain_keys, $"{place}.chain");
      int den = integer(given.get("den"), LOWEST_CHAIN, U8_MAX, $"{place}.chain.den");
      int cap = integer(given.get("cap"), 1, MAX_CHAIN_CAP, $"{place}.chain.cap");

      if (BigInteger.Pow(den, cap) > int.MaxValue)
      {
         throw new ManifestError($"{place}.chain: den^cap must stay below 2^31");
      }

      object? kept_by = given.get("kept_by");
      return kept_by is null || position(move_flags, kept_by) >= 0
         ? new ChainInfo(den, cap, (string?)kept_by)
         : throw new ManifestError($"{place}.chain.kept_by: a move flag (move_flags: {listed(move_flags)})");
   }

   private int source_of(object? value, string place)
   {
      if (value is null)
      {
         return NONE8;
      }

      if (position(BOUND_TO, value) < 0)
      {
         throw new ManifestError($"{place}.bound_to: {string.Join(" or ", BOUND_TO.Select(quote))}");
      }

      return sources < MAX_BOUND
         ? sources++
         : throw new ManifestError($"{place}: at most {MAX_BOUND} bound volatiles (bound_to) in all");
   }

   private static int cleared_by(JsonObject entry, string place)
   {
      List<string> names = name_list(entry.get("clears_on", new JsonArray(CLEARS_ON.Keys)), $"{place}.clears_on");
      return names.All(CLEARS_ON.ContainsKey)
         ? names.Sum(name => CLEARS_ON[name])
         : throw new ManifestError($"{place}.clears_on: {string.Join(", ", CLEARS_ON.Keys)}");
   }

   private static (int, int)? skip_of(object? value, string place)
   {
      return value is true ? (1, 1) : is_true(value) ? odds(value, $"{place}.skip", U8_MAX) : null;
   }

   private OrderedDictionary<string, ConditionText> texts_of(JsonObject entry, string place)
   {
      if (entry.get("texts", new JsonObject()) is not JsonObject given)
      {
         throw new ManifestError($"{place}.texts must map names to texts or {{\"message\": name}}");
      }

      OrderedDictionary<string, ConditionText> found = [];

      foreach ((string slot, object? value) in given)
      {
         found[slot] = value is JsonObject reference
            ? new ConditionText(message_of(reference, $"{place}.texts.{slot}"), null)
            : new ConditionText(null, texts.term_text(value, $"{place}.texts.{slot}", ["user", "target"]));
      }

      return found;
   }

   private string message_of(JsonObject reference, string place)
   {
      return reference.Count == 1 && reference.text("message") is string name && messages.Contains(name)
         ? name
         : throw new ManifestError($"{place}: {{\"message\": NAME}} names an engine message the manifest gives " +
                                   $"(messages: {string.Join(", ", messages.Where(one => one is not null))})");
   }

   private JsonArray list(object? value, string key, int most)
   {
      return value is JsonArray entries && entries.Count <= most
         ? entries
         : throw new ManifestError($"{where}: {key} must be a list of at most {most} records");
   }

   private List<T> distinct<T>(List<T> found, string key) where T : ConditionInfo
   {
      return found.Select(one => one.source_name).Distinct().Count() == found.Count
         ? found
         : throw new ManifestError($"{where}: {key}: two records share a name");
   }
}
