using Jade.Core.Json;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Compilers.Bestiaries;

/// <summary>A condition of a reveal rule.</summary>
/// <param name="kind">"seen", "caught", "at_least" or "research_level".</param>
/// <param name="parameter">The counter's number, for "at_least".</param>
/// <param name="least">The least value or level.</param>
public sealed record RevealTest(string kind, int parameter = 0, long least = 0);

/// <summary>A rule that shows parameters and functions.</summary>
/// <param name="subjects">Their numbers.</param>
/// <param name="tests">The conditions; all must hold.</param>
public sealed record RevealRule(IReadOnlyList<int> subjects, IReadOnlyList<RevealTest> tests);

/// <summary>What a player knows of an entry.</summary>
/// <param name="is_seen">Whether it was seen.</param>
/// <param name="is_caught">Whether it was caught.</param>
/// <param name="counters">The counters by parameter number.</param>
/// <param name="research_level">The entry's research level.</param>
public sealed record EntryProgress(bool is_seen, bool is_caught, IReadOnlyDictionary<int, long> counters,
                                   int research_level = 0);

/// <summary>Which parameters and functions an entry shows.</summary>
/// <param name="name">The function's name.</param>
/// <param name="rules">Its rules.</param>
public sealed record BestiaryReveal(string name, IReadOnlyList<RevealRule> rules)
{
   private const int MAX_CONDITIONS = 255;
   private const int MAX_LEVEL = 255;
   private const string SEEN = "seen";
   private const string CAUGHT = "caught";

   /// <summary>The conditions that are one word.</summary>
   public static IReadOnlyList<string> words { get; } = [SEEN, CAUGHT];

   /// <summary>Whether a subject shows: a rule that names it holds, or none names it.</summary>
   /// <param name="subject">Its number.</param>
   /// <param name="progress">What the player knows.</param>
   public bool shows(int subject, EntryProgress progress)
   {
      List<RevealRule> naming = rules.Where(rule => rule.subjects.Contains(subject)).ToList();
      return naming.Count == 0 || naming.Any(rule => rule.tests.All(test => holds(test, progress)));
   }

   /// <summary>Reads the reveal function.</summary>
   internal static BestiaryReveal read(BestiaryFunction function, IReadOnlyList<BestiaryFunction> functions,
                                       IReadOnlyList<BestiaryParameter> parameters, string where)
   {
      string at = $"{where}: function {JsonText.repr(function.name)} rules";
      JsonArray listed = function.source.get("rules") as JsonArray ??
                         throw new ManifestError($"{at}: a list of {{\"params\": [names], \"when\": ...}}");
      OrderedDictionary<string, int> subjects = [];

      foreach ((int i, BestiaryParameter parameter) in parameters.Index())
      {
         subjects[parameter.name] = i;
      }

      foreach ((int i, BestiaryFunction other) in functions.Index().Where(f => f.Item.kind != REVEAL))
      {
         subjects[other.name] = FUNCTION_SUBJECT + i;
      }

      List<RevealRule> rules = listed.Index().Select(
         rule => read_rule(rule.Item, subjects, functions, parameters, $"{at}[{rule.Index}]")).ToList();
      return rules.Sum(rule => rule.subjects.Count) <= MAX_RECORDS &&
             rules.Sum(rule => (long)rule.subjects.Count * rule.tests.Count) <= MAX_RECORDS
         ? new BestiaryReveal(function.name, rules)
         : throw new ManifestError($"{at}: too many rules (at most {MAX_RECORDS} rule records and conditions)");
   }

   private static bool holds(RevealTest test, EntryProgress progress)
   {
      return test.kind switch
      {
         SEEN => progress.is_seen || progress.is_caught,
         CAUGHT => progress.is_caught,
         RESEARCH_LEVEL => progress.research_level >= test.least,
         _ => progress.counters.GetValueOrDefault(test.parameter) >= test.least,
      };
   }

   private static RevealRule read_rule(object? value, OrderedDictionary<string, int> subjects,
                                       IReadOnlyList<BestiaryFunction> functions,
                                       IReadOnlyList<BestiaryParameter> parameters, string where)
   {
      JsonObject rule = check_keys(value, "reveal_rule", where);

      if (rule.get("params") is not JsonArray { Count: > 0 } names || !names.All(name => name is string) ||
          names.Distinct().Count() != names.Count)
      {
         throw new ManifestError($"{where}: params lists the parameters and functions it shows, each once");
      }

      List<int> shown = names.OfType<string>().Select(
         name => subjects.TryGetValue(name, out int subject) ? subject : throw new ManifestError(
            $"{where}: unknown parameter or function {JsonText.repr(name)} " +
            $"({(subjects.Count > 0 ? string.Join(", ", subjects.Keys) : "the manifest declares none")})")).ToList();
      object when = rule.get("when") ?? throw new ManifestError(
         $"{where}: needs a when: \"seen\", \"caught\", {{\"param\": counter, \"at_least\": N}} or a list of them " +
         "(all must hold)");
      JsonArray conditions = when as JsonArray ?? new JsonArray([when]);
      return conditions.Count is >= 1 and <= MAX_CONDITIONS
         ? new RevealRule(shown, conditions.Index().Select(
            condition => read_test(condition.Item, functions, parameters, $"{where} when[{condition.Index}]"))
            .ToList())
         : throw new ManifestError($"{where}: when lists 1 to {MAX_CONDITIONS} conditions");
   }

   private static RevealTest read_test(object? value, IReadOnlyList<BestiaryFunction> functions,
                                       IReadOnlyList<BestiaryParameter> parameters, string where)
   {
      if (value is string word && words.Contains(word))
      {
         return new RevealTest(word);
      }

      if (value is not JsonObject condition)
      {
         throw new ManifestError($"{where}: \"seen\", \"caught\", {{\"param\": counter, \"at_least\": N}} or " +
                                 $"{{\"research_level\": N}}, got {JsonText.repr(value)}");
      }

      if (condition.ContainsKey(RESEARCH_LEVEL))
      {
         return research_test(condition, functions, where);
      }

      check_keys(condition, AT_LEAST, where);
      int counter = parameters.ToList().FindIndex(p => p.is_counter && p.name.Equals(condition.get("param")));

      if (counter < 0)
      {
         List<string> known = parameters.Where(p => p.is_counter).Select(p => p.name).ToList();
         throw new ManifestError(
            $"{where}: param names a save number parameter (a counter: " +
            $"{(known.Count > 0 ? string.Join(", ", known) : "the manifest declares none")}), got " +
            JsonText.repr(condition.get("param")));
      }

      return new RevealTest(AT_LEAST, counter,
                            integer(condition.get("at_least"), int.MinValue, int.MaxValue, $"{where} at_least"));
   }

   private static RevealTest research_test(JsonObject condition, IReadOnlyList<BestiaryFunction> functions,
                                           string where)
   {
      check_keys(condition, RESEARCH_LEVEL, where);
      string research = functions.FirstOrDefault(f => f.kind == RESEARCH)?.name ?? throw new ManifestError(
         $"{where}: research_level asks the research function's level, but the manifest declares no research function");
      object? named = condition.get("research", research);
      return research.Equals(named)
         ? new RevealTest(RESEARCH_LEVEL, 0, integer(condition.get(RESEARCH_LEVEL), 0, MAX_LEVEL,
                                                     $"{where} research_level"))
         : throw new ManifestError($"{where}: research names the research function ({JsonText.repr(research)}), got " +
                                   JsonText.repr(named));
   }
}
