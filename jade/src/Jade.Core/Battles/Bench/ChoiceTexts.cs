using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Battles.Bench.ScenarioWords;

namespace Jade.Core.Battles.Bench;

/// <summary>The choices and answers of a scenario as texts, one per line.</summary>
internal static class ChoiceTexts
{
   private const string SEPARATOR = "|";
   private const string MARK = "@";

   /// <summary>The choices, a line per turn.</summary>
   public static string choices(IEnumerable<object?> given) => string.Join("\n", given.Select(turn));

   /// <summary>Reads the choices.</summary>
   /// <exception cref="DocumentError">A line is no choice.</exception>
   public static JsonArray read_choices(string text)
   {
      JsonArray made = [];

      foreach ((int number, string line) in lines(text))
      {
         try
         {
            string[] parts = line.Split(SEPARATOR);
            made.Add(parts.Length == 1 ? read_choice(line) : new JsonArray(parts.Select(read_choice)));
         }
         catch (DocumentError error)
         {
            throw new DocumentError($"choices line {number}: {error.Message}");
         }
      }

      return made;
   }

   /// <summary>The answers, a line each.</summary>
   public static string answers(IEnumerable<object?> given)
   {
      return string.Join("\n", given.Select(one => one is JsonObject { Count: 1 } answer
         ? $"{answer.GetAt(0).Key} {Checks.shown(answer.GetAt(0).Value)}" : JsonText.format_flat(one)));
   }

   /// <summary>Reads the answers.</summary>
   /// <exception cref="DocumentError">A line is no answer.</exception>
   public static JsonArray read_answers(string text)
   {
      JsonArray made = [];

      foreach ((int number, string line) in lines(text))
      {
         (string kind, string value) = halves(line.Trim());

         if (!ANSWER_KINDS.Contains(kind) || count(value) is not object answer)
         {
            throw new DocumentError($"answers line {number}: {Checks.quote(line.Trim())}: KIND N with KIND one of " +
                                    string.Join(", ", ANSWER_KINDS));
         }

         made.Add(new JsonObject { [kind] = answer });
      }

      return made;
   }

   private static string turn(object? choice) => choice switch
   {
      JsonArray several => string.Join($" {SEPARATOR} ", several.Select(turn)),
      string word => word,
      JsonObject move when move.ContainsKey(MOVE) => $"move {Checks.shown(move[MOVE])}" +
         (move.ContainsKey(TARGET) ? $" {MARK}{Checks.shown(move[TARGET])}" : ""),
      JsonObject other when other.ContainsKey(SWITCH) => $"switch {Checks.shown(other[SWITCH])}",
      _ => JsonText.format_flat(choice),
   };

   private static object read_choice(string text)
   {
      string choice = text.Trim();

      if (choice is FIRST_MOVE or RUN_AWAY)
      {
         return choice;
      }

      (string word, string rest) = halves(choice);

      if (word == SWITCH && count(rest) is object member)
      {
         return new JsonObject { [SWITCH] = member };
      }

      if (word == MOVE && rest.Length > 0)
      {
         return read_move(text, rest);
      }

      throw new DocumentError($"{Checks.quote(text)}: a choice is first, run, move SLOT|NAME [{MARK}TARGET] or " +
                              "switch MEMBER");
   }

   private static JsonObject read_move(string text, string rest)
   {
      int at = rest.LastIndexOf(MARK, StringComparison.Ordinal);
      string move = (at < 0 ? rest : rest[..at]).Trim();
      object? target = at < 0 ? null : count(rest[(at + MARK.Length)..].Trim());

      if (move.Length == 0 || (at >= 0 && target is null))
      {
         throw new DocumentError($"{Checks.quote(text)}: move SLOT|NAME [{MARK}TARGET]");
      }

      JsonObject made = new() { [MOVE] = count(move) ?? move };
      made.put(TARGET, target);
      return made;
   }

   /// <summary>The number a text of digits is, or null.</summary>
   private static object? count(string text)
   {
      return text.All(char.IsAsciiDigit) ? number(text) : null;
   }

   private static (string first, string rest) halves(string text)
   {
      int space = text.IndexOf(' ');
      return space < 0 ? (text, "") : (text[..space], text[(space + 1)..].Trim());
   }

   private static IEnumerable<(int number, string text)> lines(string text)
   {
      return text.ReplaceLineEndings("\n").Split('\n').Index().Where(line => Given.is_filled(line.Item))
                 .Select(line => (line.Index + 1, line.Item));
   }
}
