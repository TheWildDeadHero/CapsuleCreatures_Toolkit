using System.Text.RegularExpressions;

namespace Jade.Core.Engine;

/// <summary>Reads what the engine's headers say about the members of a struct and the values of an enum.</summary>
public static partial class EngineHeader
{
   private const string HEADERS = "include";
   private const string COUNT_PREFIX = "NUM_";

   private static readonly Dictionary<string, (DateTime time, string text)> read = [];

   /// <summary>The remark behind each member of a struct, or nothing without the engine.</summary>
   /// <param name="header">The header below include/, such as "capsule/text/window.h".</param>
   /// <param name="name">The struct's name.</param>
   public static Dictionary<string, string> remarks(string header, string name)
   {
      string text = text_of(header);
      int start = text.IndexOf($"struct {name}\n", StringComparison.Ordinal);
      Dictionary<string, string> found = [];

      if (start >= 0)
      {
         int end = text.IndexOf("\n};", start, StringComparison.Ordinal);

         foreach (Match line in member().Matches(text[start..(end < 0 ? text.Length : end)]))
         {
            found[line.Groups["name"].Value] = line.Groups["remark"].Value.Trim();
         }
      }

      return found;
   }

   /// <summary>The names of an enum's values, or nothing without the engine. The one that counts them is left out.
   /// </summary>
   /// <param name="header">The header below include/.</param>
   /// <param name="name">The enum's name.</param>
   public static List<string> values(string header, string name)
   {
      Match found = Regex.Match(text_of(header),
                                $@"enum\s+(?:class\s+)?{Regex.Escape(name)}\b[^{{;]*\{{(?<body>.*?)\}};",
                                RegexOptions.Singleline);
      return comment().Replace(found.Groups["body"].Value, "").Split(',').Select(part => part.Split('=')[0].Trim())
                      .Where(value => value.Length > 0 &&
                             !value.StartsWith(COUNT_PREFIX, StringComparison.Ordinal)).ToList();
   }

   /// <summary>The text of a header, or nothing without the engine.</summary>
   /// <param name="header">The header below include/.</param>
   public static string text_of(string header)
   {
      string? path = EngineFolder.path is string engine ? Path.Combine(engine, HEADERS, header) : null;

      if (path is null || !File.Exists(path))
      {
         return "";
      }

      DateTime time = File.GetLastWriteTimeUtc(path);

      lock (read)
      {
         if (!read.TryGetValue(path, out (DateTime time, string text) known) || known.time != time)
         {
            read[path] = known = (time, File.ReadAllText(path).ReplaceLineEndings("\n"));
         }

         return known.text;
      }
   }

   [GeneratedRegex(@"^\s*[\w:]+\*?\s+(?<name>\w+)\s*(?:=[^;\n]+|\{\})\s*;\s*///<\s*(?<remark>.*)$",
                   RegexOptions.Multiline)]
   private static partial Regex member();

   [GeneratedRegex("//[^\\n]*")]
   private static partial Regex comment();
}
