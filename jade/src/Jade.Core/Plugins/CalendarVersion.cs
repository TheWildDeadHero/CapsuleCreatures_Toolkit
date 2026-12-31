using System.Globalization;
using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Plugins;

/// <summary>A release's version: the UTC date and the minutes since midnight, YYYY.MM.DD.MMMM.</summary>
internal static partial class CalendarVersion
{
   /// <summary>The release of the Python editor this program does the same as.</summary>
   public const string STUDIO = "2026.12.28.1297";

   private const int LAST_MINUTE = 1439;

   /// <summary>Reads a version; versions compare as they were made.</summary>
   /// <exception cref="DocumentError">It is none.</exception>
   public static DateTime parse(object? text)
   {
      if (text is not string version || pattern().Match(version) is not { Success: true } match)
      {
         throw new DocumentError($"version {JsonText.repr(text)} must be zero-padded YYYY.MM.DD.MMMM (UTC date, " +
                                 "minutes since 00:00)");
      }

      int minutes = int.Parse(match.Groups["minutes"].ValueSpan, CultureInfo.InvariantCulture);
      return DateTime.TryParseExact(match.Groups["date"].ValueSpan, "yyyy.MM.dd", CultureInfo.InvariantCulture,
                                    DateTimeStyles.None, out DateTime date) && minutes <= LAST_MINUTE
         ? date.AddMinutes(minutes)
         : throw new DocumentError($"version {JsonText.repr(text)} is not a real UTC date and minute");
   }

   /// <summary>Whether a version meets a requirement such as ">=2026.01.01.0000,&lt;2027.01.01.0000".</summary>
   public static bool satisfies(string version, string requirement)
   {
      DateTime given = parse(version);

      foreach (string part in requirement.Split(','))
      {
         if (clause().Match(part) is not { Success: true } match)
         {
            throw new DocumentError($"requirement {JsonText.repr(requirement)}: each clause is an operator and a " +
                                    "version");
         }

         int order = given.CompareTo(parse(match.Groups["version"].Value));
         bool is_met = match.Groups["operator"].Value switch
         {
            ">=" => order >= 0,
            "<=" => order <= 0,
            "==" => order == 0,
            ">" => order > 0,
            _ => order < 0,
         };

         if (!is_met)
         {
            return false;
         }
      }

      return true;
   }

   [GeneratedRegex(@"\A(?<date>[0-9]{4}\.[0-9]{2}\.[0-9]{2})\.(?<minutes>[0-9]{4})\z")]
   private static partial Regex pattern();

   [GeneratedRegex(@"\A\s*(?<operator>>=|<=|==|>|<)\s*(?<version>\S+)\s*\z")]
   private static partial Regex clause();
}
