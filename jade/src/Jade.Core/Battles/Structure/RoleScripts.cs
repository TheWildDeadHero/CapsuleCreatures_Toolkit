using System.Globalization;
using System.Text.RegularExpressions;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>What of the scripts names a record role, or a custom role's number that would move.</summary>
internal static partial class RoleScripts
{
   private const string RECORD = "record";

   private static readonly string[] statements = ["role_get", "role_set"];

   /// <summary>The users of a role in the scripts and the placeholders.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="name">The role.</param>
   /// <param name="first_moved">The first number that moves when the role goes, if one does.</param>
   public static List<string> users(BattleProject project, string name, int? first_moved = null)
   {
      if (manifest_of(project) is not (string path, JsonObject manifest))
      {
         return [];
      }

      int end = RecordLayout.FIRST_CUSTOM + Record.rows(project).Count(row => row.is_custom);
      List<string> found = [];

      foreach (string source in manifest.texts("sources"))
      {
         try
         {
            string text = File.ReadAllText(Path.Combine(Path.GetDirectoryName(path)!, source));

            foreach ((int line, string statement, string role) in uses_in(text))
            {
               if (role == name)
               {
                  found.Add($"scripts: {source} line {line} ({statement} {name})");
               }
               else if (number_of(role) is long number && number >= first_moved && number < end)
               {
                  found.Add($"scripts: {source} line {line} ({statement} role ID {role}: a custom role's ID moves)");
               }
            }
         }
         catch (Exception e) when (e is IOException or UnauthorizedAccessException)
         {
            // The scripts' own page reports a source that can't be read.
         }
      }

      JsonObject placeholders = manifest.child("placeholders") ?? [];
      found.AddRange(placeholders.Keys.Where(key => placeholders.child(key)?.text(RECORD) == name)
                                 .Select(key => $"scripts: placeholder {{{key}}} ({RECORD} {name})"));
      return found;
   }

   private static (string path, JsonObject manifest)? manifest_of(BattleProject project)
   {
      if (project.scripts_file is not string path)
      {
         return null;
      }

      try
      {
         return JsonText.load(path) is JsonObject manifest &&
                (manifest.text("battle") is not string named || PathText.real(
                    Path.Combine(Path.GetDirectoryName(path)!, named)) == PathText.real(project.battle.path))
            ? (path, manifest) : null;
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or FormatException or DocumentError)
      {
         return null;
      }
   }

   // The second argument of each of the two statements.
   private static IEnumerable<(int line, string statement, string role)> uses_in(string text)
   {
      List<(string word, int line)> words = [];
      int line = 1;

      foreach (Match match in token().Matches(text))
      {
         if (match.Groups[1].Success)
         {
            words.Add((match.Value, line));
         }

         line += match.Value.Count(one => one == '\n');
      }

      for (int i = 0; i + 1 < words.Count; i++)
      {
         if (!statements.Contains(words[i].word) || words[i + 1].word != "(")
         {
            continue;
         }

         for (int at = i + 2, depth = 0; at + 1 < words.Count && depth >= 0; at++)
         {
            depth += words[at].word switch { "(" => 1, ")" => -1, _ => 0 };

            if (words[at].word == "," && depth == 0)
            {
               yield return (words[i].line, words[i].word, words[at + 1].word);
               break;
            }
         }
      }
   }

   private static long? number_of(string text)
   {
      return !char.IsAsciiDigit(text[0]) ? null
         : text.StartsWith("0x", StringComparison.OrdinalIgnoreCase)
            ? long.TryParse(text[2..], NumberStyles.HexNumber, CultureInfo.InvariantCulture, out long hex) ? hex : null
            : long.TryParse(text, out long number) ? number : null;
   }

   [GeneratedRegex("""\s+|//[^\n]*|/\*.*?\*/|("(?:[^"\\\n]|\\.)*"|[A-Za-z0-9_]+|.)""", RegexOptions.Singleline)]
   private static partial Regex token();
}
