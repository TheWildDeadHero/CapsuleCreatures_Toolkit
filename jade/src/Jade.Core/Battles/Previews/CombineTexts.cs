using System.Globalization;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Previews;

/// <summary>What a combination method makes of some inputs, in words.</summary>
internal static class CombineTexts
{
   private const char EQUALS = '=';

   private static readonly string[] game_prefixes = ["flag.", "var."];
   private static readonly string[] offer_words = ["the player picks one", "a draw picks one", "the highest weight"];

   /// <summary>What a method of a battle makes of its inputs.</summary>
   /// <exception cref="DocumentError">The battle does not compile, or an input does not exist.</exception>
   public static CombineOutcome preview(BattleProject project, string name, IReadOnlyList<JsonObject> records,
                                        JsonObject? context = null, IReadOnlyDictionary<string, long>? game = null)
   {
      if (project.compile() is not (BattleInfo battle, _))
      {
         throw new DocumentError($"the battle data does not compile: {project.compile().problem}");
      }

      try
      {
         CombineOutcome outcome = CombinePreview.of(battle, name, records, context, game);
         CombineMethod method = CombineValues.method_of(battle, name).method;

         if (outcome.species is string species)
         {
            CombinePassing passing = new(battle, method, battle.species.FindIndex(one => one.name == species), records);
            outcome = outcome with { moves = passing.moves(), lists = passing.lists(context, game) };
         }

         return outcome with
         {
            group_name = group_name(project, method, outcome.rule, outcome.group),
            options = outcome.options.Select(
               one => one with { group_name = group_name(project, method, one.rule, one.group) }).ToList(),
         };
      }
      catch (ManifestError problem)
      {
         throw new DocumentError(problem.Message);
      }
   }

   /// <summary>The outcome in a line.</summary>
   public static string text_of(CombineOutcome outcome, IReadOnlyList<JsonObject> records)
   {
      string head = string.Join(" + ", records.Select((record, i) => input_text(
         record, i < outcome.quantities.Count ? outcome.quantities[i] : 0)));

      if (outcome.status != CombineOutcome.OK)
      {
         return $"{head} -> refused: {outcome.status}" + (outcome.slot is int slot ? $" (slot {slot})" : "");
      }

      bool offers = outcome.chooser != CombineCompiler.RESULT_CHOOSERS[0];
      string result = outcome.species is not null || outcome.rule is not null
         ? result_text(outcome.species, outcome.group_name) : offers ? "not known yet" : "only by chance";
      string unsure = offers ? offer_text(outcome)
         : outcome.chances.Count > 0 ? $"; by chance rule {string.Join(", ", outcome.chances)} instead" : "";
      return $"{head} -> {result} (level {outcome.level}" + (outcome.rule is int rule ? $", rule {rule}" : "") +
             $", odds {outcome.odds}" + (outcome.fee != 0 ? $", fee {outcome.fee}" : "") + ")" +
             (outcome.moves.Count > 0 ? $"; moves {string.Join(", ", outcome.moves)}" : "") +
             string.Concat(outcome.lists.Where(one => one.entries.Count > 0).Select(list_text)) + unsure;
   }

   /// <summary>Reads what a person typed about the game: "NAME=VALUE, flag.NAME=1, var.NAME=5".</summary>
   /// <exception cref="DocumentError">It is none.</exception>
   public static (JsonObject context, Dictionary<string, long> game) read_state(string text)
   {
      JsonObject context = [];
      Dictionary<string, long> game = [];

      foreach (string pair in text.Split(',').Select(one => one.Trim()).Where(one => one.Length > 0))
      {
         int at = pair.IndexOf(EQUALS);
         string name = at < 0 ? pair : pair[..at].Trim();
         string value = at < 0 ? "" : pair[(at + 1)..].Trim();

         if (name.Length == 0 || value.Length == 0)
         {
            throw new DocumentError($"{Checks.quote(pair)}: NAME=VALUE");
         }

         long? number = long.TryParse(value, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture,
                                      out long read) ? read : null;

         if (game_prefixes.Any(prefix => name.StartsWith(prefix, StringComparison.Ordinal)))
         {
            game[name] = number ?? throw new DocumentError($"{name}: a number");
         }
         else
         {
            context[name] = number is long given ? given : value;
         }
      }

      return (context, game);
   }

   private static string? group_name(BattleProject project, CombineMethod method, int? rule, int? group)
   {
      if (rule is not int one || group is not int value)
      {
         return null;
      }

      List<string> names = CombineRules.key_values(project, method.tables[method.rules[one].table].key);
      return value < names.Count ? names[value] : $"{value}";
   }

   private static string input_text(JsonObject record, long quantity)
   {
      return CombineValues.is_item(record) ? $"{Math.Max(quantity, 1)} {record.get(CombineValues.ITEM)}"
         : $"{record.get("species")} Lv {record.get("level", 1L)}";
   }

   private static string result_text(string? species, string? group) => species ?? $"a random member of {group}";

   private static string option_text(CombineOption option, CombineOutcome outcome)
   {
      List<string> parts = [$"rule {option.rule}"];

      if (option.fee != 0)
      {
         parts.Add($"fee {option.fee}");
      }

      if (outcome.chooser == CombineCompiler.RESULT_CHOOSERS[2])
      {
         parts.Add($"weight {option.weight} of {outcome.options.Sum(one => one.weight)}");
      }
      else if (outcome.chooser == CombineCompiler.RESULT_CHOOSERS[3])
      {
         parts.Add($"weight {option.weight}");
      }

      if (option.by_chance)
      {
         parts.Add("by chance");
      }

      return $"{result_text(option.species, option.group_name)} ({string.Join(", ", parts)})";
   }

   private static string offer_text(CombineOutcome outcome)
   {
      if (outcome.options.Count <= 1 && outcome.species is not null)
      {
         return "";
      }

      int chooser = Checks.position(CombineCompiler.RESULT_CHOOSERS, outcome.chooser);
      return $"; {offer_words[chooser - 1]} of {outcome.options.Count}: " +
             string.Join(", ", outcome.options.Select(one => option_text(one, outcome)));
   }

   private static string list_text(PassedList list)
   {
      return $"; {list.role} ({list.chooser} picks {list.limit}): " +
             string.Join(", ", list.entries.Select(one => $"{one.name} {one.amount}"));
   }
}
