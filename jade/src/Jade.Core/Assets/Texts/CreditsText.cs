using System.Globalization;
using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Texts;

/// <summary>One page of the credits.</summary>
/// <param name="heading">The heading.</param>
/// <param name="names">The lines below it.</param>
public sealed record CreditsPage(string heading, string names);

/// <summary>The credits: pairs of text assets, "text:CREDITS HEAD 01" and "text:CREDITS NAMES 01".</summary>
public static class CreditsText
{
   /// <summary>What the keys start with when the game doesn't choose another word.</summary>
   public const string PREFIX = "CREDITS";

   /// <summary>Lines of names a page shows.</summary>
   public const int NAMES_ROWS = 4;

   private const int MIN_DIGITS = 2;
   private const string HEAD = "HEAD";

   /// <summary>Whether a key belongs to the credits.</summary>
   public static bool is_credits_key(string? key, string prefix = PREFIX) => pattern(prefix).IsMatch(key ?? "");

   /// <summary>The pages of a manifest, in the order of their numbers.</summary>
   public static List<CreditsPage> pages_of(Document manifest, string prefix = PREFIX)
   {
      Regex keys = pattern(prefix);
      SortedDictionary<long, CreditsPage> pages = [];

      foreach (JsonObject asset in manifest.assets("text"))
      {
         Match match = keys.Match(asset.text("key") ?? "");

         if (!match.Success)
         {
            continue;
         }

         long number = long.Parse(match.Groups["number"].Value, CultureInfo.InvariantCulture);
         CreditsPage page = pages.GetValueOrDefault(number, new CreditsPage("", ""));
         string text = asset.text("text") ?? "";
         bool is_heading = match.Groups["part"].Value.Equals(HEAD, StringComparison.OrdinalIgnoreCase);
         pages[number] = is_heading ? page with { heading = text } : page with { names = text };
      }

      return pages.Values.ToList();
   }

   /// <summary>Replaces the pages of a manifest; the new texts stand where the first old one stood.</summary>
   public static void set_pages(Document manifest, IReadOnlyList<CreditsPage> pages, string prefix = PREFIX)
   {
      Regex keys = pattern(prefix);
      bool is_old(object? asset) => asset is JsonObject text && text.text("kind") == "text" &&
                                    keys.IsMatch(text.text("key") ?? "");
      JsonArray assets = manifest.data.array_or_new("assets");
      int first = assets.FindIndex(is_old);
      List<object?> kept = assets.Where(asset => !is_old(asset)).ToList();
      int digits = Math.Max(MIN_DIGITS, pages.Count.ToString(CultureInfo.InvariantCulture).Length);
      List<JsonObject> added = pages.SelectMany((page, i) =>
      {
         string number = (i + 1).ToString(CultureInfo.InvariantCulture).PadLeft(digits, '0');
         return new[]
         {
            text_asset($"text:{prefix} HEAD {number}", page.heading),
            text_asset($"text:{prefix} NAMES {number}", page.names),
         };
      }).ToList();
      kept.InsertRange(first < 0 ? kept.Count : first, added);
      manifest.data["assets"] = new JsonArray(kept);
      added.ForEach(asset => manifest.check_new_key(asset.get("key"), asset));
   }

   /// <summary>Reads pages from a text file: blocks between blank lines, the first line of each its heading.</summary>
   public static List<CreditsPage> parse(string source)
   {
      List<CreditsPage> pages = [];
      List<string> block = [];

      foreach (string line in source.Replace("\r\n", "\n").Split('\n').Append(""))
      {
         if (!string.IsNullOrWhiteSpace(line))
         {
            block.Add(line.TrimEnd());
         }
         else if (block.Count > 0)
         {
            pages.Add(new CreditsPage(block[0].Trim(), string.Join('\n', block.Skip(1))));
            block.Clear();
         }
      }

      return pages;
   }

   /// <summary>Writes pages as a text file.</summary>
   public static string format(IReadOnlyList<CreditsPage> pages)
   {
      IEnumerable<string> blocks = pages.Select(p => p.names.Length > 0 ? $"{p.heading}\n{p.names}" : p.heading);
      return string.Join("\n\n", blocks) + (pages.Count > 0 ? "\n" : "");
   }

   private static JsonObject text_asset(string key, string text)
   {
      return new JsonObject { ["key"] = key, ["kind"] = "text", ["text"] = text };
   }

   private static Regex pattern(string prefix)
   {
      return new Regex($@"^text:{Regex.Escape(prefix)} (?<part>HEAD|NAMES) (?<number>\d+)\n?\z",
                       RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
   }
}
