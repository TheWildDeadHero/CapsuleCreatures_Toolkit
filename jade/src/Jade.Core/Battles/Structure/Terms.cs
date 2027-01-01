using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>What the game calls a concept.</summary>
internal readonly record struct TermWords(string one, string many);

/// <summary>The words of the battle for what the engine calls creatures, moves and so on.</summary>
internal static class Terms
{
   public const string KEY = "terms";
   private const string ONE = "one";
   private const string MANY = "many";

   private static readonly Dictionary<string, string> kind_concepts = new()
   {
      [BattleKinds.TYPES] = "type", [BattleKinds.CATEGORIES] = "category", [BattleKinds.MOVES] = "move",
      [BattleKinds.SPECIES] = "species", [BattleKinds.PARTIES] = "party", [BattleKinds.PRESENTERS] = "presenter",
      [BattleKinds.PASSIVES] = "passive", [BattleKinds.ITEMS] = "item", [BattleKinds.STATUSES] = "status",
      [BattleKinds.WEATHERS] = "weather", [BattleKinds.TRAITS] = "trait", [BattleKinds.FORMATS] = "format",
   };

   /// <summary>The engine's own words.</summary>
   public static OrderedDictionary<string, TermWords> usual { get; } = new(
      BattleMessages.compile_terms(new JsonObject(), KEY).Select(one =>
                                                                 KeyValuePair.Create(one.Key, words(one.Value))));

   /// <summary>Whether the battle has a word of its own for a concept.</summary>
   public static bool is_own(BattleProject project, string concept) => given(project).ContainsKey(concept);

   /// <summary>The words of every concept.</summary>
   public static OrderedDictionary<string, TermWords> all(BattleProject project)
   {
      OrderedDictionary<string, TermWords> found = new(usual);

      foreach ((string concept, object? value) in given(project).Where(one => usual.ContainsKey(one.Key)))
      {
         JsonObject? pair = value as JsonObject;

         if ((value as string ?? pair?.text(ONE)) is string one)
         {
            object? many = pair?.ContainsKey(MANY) == true ? pair[MANY] : plural_of(project, one);
            found[concept] = many is string several ? new TermWords(one, several) : found[concept];
         }
      }

      return found;
   }

   /// <summary>The word for one or for many of a concept.</summary>
   public static string word(BattleProject project, string concept, bool many = false)
   {
      return !all(project).TryGetValue(concept, out TermWords found) ? throw unknown(concept)
         : many ? found.many : found.one;
   }

   /// <summary>The word for a kind of entries.</summary>
   public static string kind_word(BattleProject project, string kind, bool many = false)
   {
      return word(project, kind_concepts[kind], many);
   }

   /// <summary>The word for many that follows from the word for one.</summary>
   public static string plural_of(BattleProject project, string one)
   {
      return BattleMessages.plural_of(one, rule(project) ?? BattleMessages.PLURAL_RULES[0]);
   }

   /// <summary>The rule for plurals, or null where nothing is said.</summary>
   public static string? rule(BattleProject project) => given(project).text(BattleMessages.PLURAL_KEY);

   /// <summary>Sets the rule for plurals; null takes it away.</summary>
   public static void set_rule(BattleProject project, string? rule)
   {
      if (rule is not null && !BattleMessages.PLURAL_RULES.Contains(rule))
      {
         throw new DocumentError(
            $"plural rules: {string.Join(", ", BattleMessages.PLURAL_RULES)}; got {JsonText.repr(rule)}");
      }

      live(project).put(BattleMessages.PLURAL_KEY, rule);
   }

   /// <summary>Gives a concept words of the game's own; null brings the engine's back.</summary>
   public static void set(BattleProject project, string concept, string? one, string? many = null)
   {
      if (!usual.ContainsKey(concept))
      {
         throw unknown(concept);
      }

      if (one is not null && string.IsNullOrWhiteSpace(one))
      {
         throw new DocumentError("a term can't be empty");
      }

      live(project).put(concept, one is null ? null : many is null ? one.Trim()
                           : new JsonObject { [ONE] = one.Trim(), [MANY] = many.Trim() });
   }

   private static TermWords words(object? value) => new(((JsonObject)value!).text(ONE)!,
                                                        ((JsonObject)value).text(MANY)!);

   private static JsonObject given(BattleProject project) => project.data_of(KEY).child(KEY) ?? [];

   private static JsonObject live(BattleProject project) => project.data_of(KEY).child_or_new(KEY);

   private static DocumentError unknown(string concept)
   {
      return new DocumentError(
         $"unknown concept {JsonText.repr(concept)} (concepts: {string.Join(", ", usual.Keys)})");
   }
}
