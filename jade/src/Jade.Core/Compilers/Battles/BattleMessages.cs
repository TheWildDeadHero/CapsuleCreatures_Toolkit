using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>A battle's messages and the words for its concepts.</summary>
internal static class BattleMessages
{
   /// <summary>The name of a message the battle doesn't have.</summary>
   public const string ABSENT = "";

   /// <summary>The engine's messages, by number.</summary>
   public static readonly IReadOnlyList<string> MESSAGES =
   [
      "appeared", "party_challenge", "send_out", "party_sends", "come_back", "used_move", "missed", "no_effect",
      "super_effective", "not_very_effective", "critical", "hit_count", "fainted", "stat_up", "stat_up2", "stat_down",
      "stat_down2", "stat_max", "stat_min", "confused", "confusion_hit", "confusion_end", "became_confused",
      "already_confused", "flinched", "protected", "protect_start", "recoil", "drained", "healed", "hp_full",
      "failed", "no_target", "passive", "item_used", "absorbed", "exp_gained", "level_up", "learned", "not_learned",
      "got_away", "cant_escape", "escape_blocked", "party_defeated", "reward", "out_of_creatures", "no_usable_move",
      "blocked",
   ];

   /// <summary>Messages only given where the data or logic names them.</summary>
   public static readonly IReadOnlyList<string> OPTIONAL_MESSAGES =
   [
      "super_effective", "not_very_effective", "hit_count", "confused", "confusion_hit", "confusion_end",
      "became_confused", "already_confused", "flinched", "protected", "protect_start", "recoil", "drained", "healed",
      "hp_full",
   ];

   /// <summary>The messages every battle gives.</summary>
   public static readonly IReadOnlyList<string> REQUIRED_MESSAGES = MESSAGES.Except(OPTIONAL_MESSAGES).ToList();

   /// <summary>Most messages, the battle's own included.</summary>
   public const int MAX_MESSAGES = 255;

   /// <summary>A message key that is gone.</summary>
   public const string RETIRED_MESSAGE = "no_pp";

   /// <summary>What replaced it.</summary>
   public const string RETIRED_MESSAGE_WHY =
      "the message no_pp is no_usable_move now (a move is usable when its cost can be paid; " +
      "tools/battle_resources.py migrates a battle)";

   /// <summary>Most characters of a concept's word.</summary>
   public const int MAX_TERM_CHARACTERS = 24;

   /// <summary>The key of the rule for forms with "many".</summary>
   public const string PLURAL_KEY = "plural";

   /// <summary>The rules for them.</summary>
   public static readonly IReadOnlyList<string> PLURAL_RULES = ["english", "same"];

   /// <summary>The concepts and their words.</summary>
   public static readonly OrderedDictionary<string, string> TERMS = new()
   {
      ["party"] = "Party", ["presenter"] = "Presenter", ["creature"] = "Creature", ["species"] = "Species",
      ["move"] = "Move", ["type"] = "Type", ["category"] = "Category", ["trait"] = "Trait", ["passive"] = "Passive",
      ["item"] = "Held item", ["status"] = "Status", ["weather"] = "Weather", ["format"] = "Format",
      ["stat"] = "Stat", ["level"] = "Level", ["exp"] = "EXP", ["reward"] = "Reward", ["growth"] = "Growth",
      ["genes"] = "Genes", ["training"] = "Training", ["awaken"] = "Awakening",
   };

   /// <summary>Placeholders every message may use.</summary>
   public static readonly IReadOnlyList<string> BASE_ARGUMENTS = ["user", "target"];

   /// <summary>The further placeholder of the messages that carry something.</summary>
   public static readonly IReadOnlyDictionary<string, string> MESSAGE_ARGUMENTS = new Dictionary<string, string>
   {
      ["party_challenge"] = "party", ["party_sends"] = "party", ["party_defeated"] = "party", ["used_move"] = "move",
      ["learned"] = "move", ["not_learned"] = "move", ["hit_count"] = "value", ["exp_gained"] = "value",
      ["level_up"] = "value", ["reward"] = "value", ["stat_up"] = "stat", ["stat_up2"] = "stat",
      ["stat_down"] = "stat", ["stat_down2"] = "stat", ["stat_max"] = "stat", ["stat_min"] = "stat",
      ["passive"] = "passive", ["item_used"] = "item",
   };

   private const string ONE = "one";
   private const string MANY = "many";
   private const string VOWELS = "aeiou";
   private const int SHORTEST_ABBREVIATION = 2;

   private static readonly Dictionary<string, string> irregular = new()
   {
      ["species"] = "species", ["series"] = "series", ["genes"] = "genes", ["training"] = "training",
      ["weather"] = "weather", ["money"] = "money", ["data"] = "data", ["info"] = "info", ["fish"] = "fish",
      ["sheep"] = "sheep", ["deer"] = "deer", ["child"] = "children", ["person"] = "people", ["man"] = "men",
      ["woman"] = "women", ["mouse"] = "mice", ["goose"] = "geese", ["foot"] = "feet", ["tooth"] = "teeth",
   };

   private static readonly string[] hissing_ends = ["s", "x", "z", "ch", "sh"];

   /// <summary>A word for many, by a rule.</summary>
   public static string plural_of(string word, string rule)
   {
      if (rule != PLURAL_RULES[0] || word.Length == 0)
      {
         return word;
      }

      int cut = word.LastIndexOf(' ') + 1;
      string head = word[..cut];
      string last = word[cut..];

      // Python's isupper(): capitals and other characters, but no small letter.
      if (length(last) >= SHORTEST_ABBREVIATION && last.Any(char.IsUpper) && !last.Any(char.IsLower))
      {
         return word;
      }

      string lower = last.ToLowerInvariant();

      if (irregular.TryGetValue(lower, out string? many))
      {
         return head + (char.IsUpper(last[0]) ? char.ToUpperInvariant(many[0]) + many[1..] : many);
      }

      if (lower.EndsWith('y') && lower.Length > 1 && !VOWELS.Contains(lower[^2]))
      {
         return head + last[..^1] + "ies";
      }

      return head + last + (hissing_ends.Any(end => lower.EndsWith(end, StringComparison.Ordinal)) ? "es" : "s");
   }

   /// <summary>The words of every concept, each for one and for many.</summary>
   public static JsonObject compile_terms(object? value, string where)
   {
      if (value is not JsonObject given)
      {
         throw new ManifestError($"{where}: must map concepts to words");
      }

      List<string> unknown = given.Keys.Where(key => !TERMS.ContainsKey(key) && key != PLURAL_KEY)
                                  .Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new ManifestError($"{where}: unknown concept(s) {string.Join(", ", unknown)} (concepts: " +
                                 $"{string.Join(", ", TERMS.Keys)})");
      }

      if (given.get(PLURAL_KEY, PLURAL_RULES[0]) is not string rule || !PLURAL_RULES.Contains(rule))
      {
         throw new ManifestError($"{where}.{PLURAL_KEY}: one of {string.Join(", ", PLURAL_RULES)}");
      }

      JsonObject words = [];

      foreach ((string concept, string usual) in TERMS)
      {
         words[concept] = term(given.get(concept, usual), given.ContainsKey(concept) ? rule : PLURAL_RULES[0],
                               $"{where}.{concept}");
      }

      return words;
   }

   /// <summary>The messages a battle declares itself.</summary>
   public static List<string> game_messages(object? messages)
   {
      return (messages as JsonObject ?? []).Keys.Where(key => !MESSAGES.Contains(key) && key != RETIRED_MESSAGE)
                                           .ToList();
   }

   /// <summary>Every message by number; null for an optional one the battle doesn't give.</summary>
   public static List<string?> declared_messages(object? messages)
   {
      JsonObject given = messages as JsonObject ?? [];
      return
      [
         .. MESSAGES.Select(key => OPTIONAL_MESSAGES.Contains(key) && !given.ContainsKey(key) ? null : key),
         .. game_messages(given),
      ];
   }

   /// <summary>The codes of every message, by number; null for one the battle doesn't give.</summary>
   /// <param name="value">The battle's messages.</param>
   /// <param name="where">The battle's file.</param>
   /// <param name="texts">Encodes them.</param>
   /// <param name="more">Further placeholders of some messages.</param>
   public static List<List<int>?> compile(object? value, string where, BattleTexts texts,
                                          IReadOnlyDictionary<string, HashSet<string>> more)
   {
      if (value is not JsonObject given)
      {
         throw new ManifestError($"{where}: messages must be an object");
      }

      if (given.ContainsKey(RETIRED_MESSAGE))
      {
         throw new ManifestError($"{where}: {RETIRED_MESSAGE_WHY}");
      }

      List<string> own = game_messages(given);
      List<string> bad = own.Where(key => !is_identifier(key)).ToList();

      if (bad.Count > 0)
      {
         throw new ManifestError($"{where}: message key(s) {string.Join(", ", bad.Select(quote))}: a message the " +
                                 "battle declares itself needs a lower-case identifier for its key");
      }

      List<string> missing = REQUIRED_MESSAGES.Where(key => !given.ContainsKey(key)).ToList();

      if (missing.Count > 0)
      {
         throw new ManifestError($"{where}: missing message(s) {string.Join(", ", missing)}");
      }

      if (MESSAGES.Count + own.Count > MAX_MESSAGES)
      {
         throw new ManifestError($"{where}: at most {MAX_MESSAGES - MESSAGES.Count} messages besides the engine's " +
                                 $"{MESSAGES.Count} (ids up to {MAX_MESSAGES - 1}; {own.Count} given)");
      }

      return MESSAGES.Concat(own).Select(key => given.ContainsKey(key)
                                            ? texts.term_text(given[key], $"messages.{key}", arguments(key, more))
                                            : null).ToList();
   }

   /// <summary>The placeholders a message may use.</summary>
   public static List<string> arguments(string message, IReadOnlyDictionary<string, HashSet<string>> more)
   {
      IEnumerable<string> own = MESSAGE_ARGUMENTS.TryGetValue(message, out string? carried) ? [carried] : [];
      return BASE_ARGUMENTS.Concat(own).Concat(more.GetValueOrDefault(message) ?? []).ToList();
   }

   private static JsonObject term(object? value, string rule, string where)
   {
      JsonObject? given = value is string word ? new JsonObject { [ONE] = word } : value as JsonObject;

      if (given is null || !given.ContainsKey(ONE) || given.Keys.Any(key => key is not (ONE or MANY)))
      {
         throw new ManifestError($"{where}: a word, or {{\"one\": word, \"many\": words}}");
      }

      object? one = given[ONE];
      object? many = given.ContainsKey(MANY) ? given[MANY] : one is string text ? plural_of(text, rule) : one;

      foreach ((string form, object? found) in new[] { (ONE, one), (MANY, many) })
      {
         if (found is not string { Length: > 0 } letters || length(letters) > MAX_TERM_CHARACTERS)
         {
            throw new ManifestError($"{where}.{form}: 1-{MAX_TERM_CHARACTERS} characters");
         }
      }

      return new JsonObject { [ONE] = one, [MANY] = many };
   }
}
