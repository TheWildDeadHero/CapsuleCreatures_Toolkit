using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Checks statuses and weathers.</summary>
internal static class ConditionCompiler
{
   /// <summary>Most move flags.</summary>
   public const int MAX_MOVE_FLAGS = 16;

   /// <summary>A status' texts, by number.</summary>
   public static readonly IReadOnlyList<string> STATUS_TEXTS = ["inflicted", RESIDUAL, SKIP, "cured", "already"];

   /// <summary>A weather's texts, by number.</summary>
   public static readonly IReadOnlyList<string> WEATHER_TEXTS = ["started", "continues", "ended", HURTS];

   /// <summary>The text shown for a lost turn.</summary>
   public const string SKIP = "skip";

   private const string RESIDUAL = "residual";
   private const string HURTS = "hurts";
   private static readonly IReadOnlyList<string> needed_status_texts = ["inflicted", "cured", "already"];
   private static readonly IReadOnlyList<string> needed_weather_texts = ["started", "continues", "ended"];
   private static readonly HashSet<string> status_text_keys = [.. STATUS_TEXTS];
   private static readonly HashSet<string> weather_text_keys = [.. WEATHER_TEXTS];
   private static readonly HashSet<string> escalating_keys = ["cap"];

   private static readonly HashSet<string> status_keys =
   [
      "name", "texts", RESIDUAL, SKIP, "cure", "turns", "immune_types", "escalating", "thawed_by_move",
      "thawed_by_hit", "cured_on_switch", "color", "handlers", "tags",
   ];

   private static readonly HashSet<string> weather_keys =
      ["name", "texts", RESIDUAL, "immune_types", "turns", "handlers", "tags"];

   /// <summary>Checks the move flags.</summary>
   public static List<string> compile_move_flags(JsonObject battle, string where)
   {
      List<string> flags = name_list(battle.get("move_flags", new JsonArray()), $"{where}: move_flags");
      return flags.Count <= MAX_MOVE_FLAGS
         ? flags
         : throw new ManifestError($"{where}: at most {MAX_MOVE_FLAGS} move_flags (MoveData::flags is 16 bits)");
   }

   /// <summary>Checks the statuses.</summary>
   public static List<StatusInfo> compile_statuses(JsonArray entries, NameIndex types, string where, BattleTexts texts,
                                                   IReadOnlyList<string> move_flags)
   {
      return entries.Select((value, i) =>
      {
         string place = $"{where}: statuses[{i}]";
         return status(check_keys(value, status_keys, place), types, place, texts, move_flags);
      }).ToList();
   }

   /// <summary>Checks the weathers.</summary>
   public static List<WeatherInfo> compile_weathers(JsonArray entries, NameIndex types, string where, BattleTexts texts)
   {
      return entries.Select((value, i) =>
      {
         string place = $"{where}: weathers[{i}]";
         return weather(check_keys(value, weather_keys, place), types, place, texts);
      }).ToList();
   }

   private static StatusInfo status(JsonObject entry, NameIndex types, string place, BattleTexts texts,
                                    IReadOnlyList<string> move_flags)
   {
      JsonObject words = words_of(entry, status_text_keys, needed_status_texts, place);
      (int, int) skip = odds_of(entry, SKIP, place);
      (int, int) cure = odds_of(entry, "cure", place);
      (int low, int high) turns = turns_of(entry, place);
      object? flag = entry.get("thawed_by_move");

      if (flag is not null && position(move_flags, flag) < 0)
      {
         throw new ManifestError($"{place}.thawed_by_move: name the move flag that cures it (move_flags: " +
                                 $"{listed(move_flags)})");
      }

      int cap = escalation_of(entry.get("escalating", false), place);
      List<string> immune = types_of(entry, types, place);
      int residual = q8(entry.get(RESIDUAL, 0L), $"{place}.{RESIDUAL}", 0, U8_MAX);
      object? hit = entry.get("thawed_by_hit");

      if (hit is not null)
      {
         types.of(hit, $"{place}.thawed_by_hit");
      }

      OrderedDictionary<string, List<int>?> found = encoded(words, STATUS_TEXTS, place, texts, ["user", "status"]);

      if (residual != 0 && found[RESIDUAL] is null)
      {
         throw new ManifestError($"{place}.texts: residual damage needs a residual text");
      }

      if ((skip != (0, 0) || turns.high != 0) && found[SKIP] is null)
      {
         throw new ManifestError($"{place}.texts: lost turns need a skip text");
      }

      return new StatusInfo
      {
         name = texts.text(entry.get("name"), $"{place}.name"), source_name = (string)entry["name"]!, texts = found,
         color = integer(entry.get("color", 0L), 0, U8_MAX, $"{place}.color"),
         tags = name_list(entry.get("tags", new JsonArray()), $"{place}.tags"),
         template = new StatusTemplate(immune, turns, skip, cure, (string?)flag, (string?)hit, residual,
                                       residual != 0 ? cap : 0, is_true(entry.get("cured_on_switch"))),
      };
   }

   private static WeatherInfo weather(JsonObject entry, NameIndex types, string place, BattleTexts texts)
   {
      JsonObject words = words_of(entry, weather_text_keys, needed_weather_texts, place);
      int residual = q8(entry.get(RESIDUAL, 0L), $"{place}.{RESIDUAL}", 0, U8_MAX);

      if (residual != 0 && !words.ContainsKey(HURTS))
      {
         throw new ManifestError($"{place}.texts: residual damage needs a hurts text");
      }

      List<string> immune = types_of(entry, types, place);
      return new WeatherInfo
      {
         name = texts.text(entry.get("name"), $"{place}.name"), source_name = (string)entry["name"]!,
         texts = encoded(words, WEATHER_TEXTS, place, texts, ["user"]),
         turns = integer(entry.get("turns", 0L), 0, U8_MAX, $"{place}.turns"),
         tags = name_list(entry.get("tags", new JsonArray()), $"{place}.tags"), residual = residual, immune = immune,
      };
   }

   private static JsonObject words_of(JsonObject entry, HashSet<string> keys, IReadOnlyList<string> needed,
                                      string place)
   {
      JsonObject words = check_keys(entry.get("texts", new JsonObject()), keys, $"{place}.texts");
      return needed.FirstOrDefault(key => !words.ContainsKey(key)) is string missing
         ? throw new ManifestError($"{place}.texts: needs {missing}")
         : words;
   }

   private static OrderedDictionary<string, List<int>?> encoded(JsonObject words, IReadOnlyList<string> order,
                                                                string place, BattleTexts texts,
                                                                IReadOnlyList<string> placeholders)
   {
      OrderedDictionary<string, List<int>?> found = [];

      foreach (string key in order)
      {
         found[key] = words.ContainsKey(key)
            ? texts.term_text(words[key], $"{place}.texts.{key}", placeholders)
            : null;
      }

      return found;
   }

   private static (int, int) odds_of(JsonObject entry, string key, string place)
   {
      return is_true(entry.get(key)) ? odds(entry[key], $"{place}.{key}", U8_MAX) : (0, 0);
   }

   private static (int, int) turns_of(JsonObject entry, string place)
   {
      JsonArray given = entry.get("turns", new JsonArray([0L, 0L])) as JsonArray is { Count: >= PAIR } pair
         ? pair
         : throw new ManifestError($"{place}.turns: [min, max]");
      int low = integer(given[0], 0, U8_MAX, $"{place}.turns");
      int high = integer(given[1], low, U8_MAX, $"{place}.turns");

      if (low == 0 != (high == 0))
      {
         throw new ManifestError($"{place}.turns: [0, 0] (no length) or both at least 1");
      }

      return high != 0 && (is_true(entry.get(SKIP)) || is_true(entry.get("cure")))
         ? throw new ManifestError($"{place}: a status with turns skips every turn until it ends; it takes no skip " +
                                   "or cure odds")
         : (low, high);
   }

   private static int escalation_of(object? value, string place)
   {
      return value is JsonObject given
         ? integer(check_keys(given, escalating_keys, $"{place}.escalating").get("cap", U8_MAX), 1, U8_MAX,
                   $"{place}.escalating.cap")
         : is_true(value) ? (int)U8_MAX : 0;
   }

   private static List<string> types_of(JsonObject entry, NameIndex types, string place)
   {
      List<string> names = name_list(entry.get("immune_types", new JsonArray()), $"{place}.immune_types");
      names.ForEach(name => types.of(name, $"{place}.immune_types"));
      return names;
   }
}
