using System.Globalization;
using System.Text.Json;
using System.Text.RegularExpressions;
using Jade.Core.Assets.Texts;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Text;

namespace Jade.Core.Assets.Tables;

/// <summary>A control code as it is written in a text.</summary>
/// <param name="name">Its name.</param>
/// <param name="code">Its byte.</param>
/// <param name="widths">The bytes of each argument.</param>
/// <param name="description">What it does.</param>
internal sealed record MarkupControl(string name, int code, IReadOnlyList<int> widths, string description)
{
   /// <summary>The control with zeros as arguments.</summary>
   public string markup => widths.Count == 0 ? $"{{{name}}}" : $"{{{name}:{string.Join(",", widths.Select(_ => 0))}}}";
}

/// <summary>What can stand in braces in a game's texts: controls, placeholders, terms and named characters.</summary>
internal sealed partial class TextMarkup
{
   private const string HEADER = "include/capsule/text/encode.h";
   private const string LIST_START = "enum class Control";
   private const string LIST_END = "};";
   private const string TERM_PREFIX = "@";
   private const string GLYPH_PREFIX = "#";

   private static readonly Dictionary<string, string> simple_controls = new()
   {
      ["prompt"] = "wait for a button, then go on", ["page"] = "wait for a button, then a new page",
   };

   private static IReadOnlyList<MarkupControl>? known_controls;

   private readonly HashSet<string> placeholders;
   private readonly HashSet<string> others;

   /// <summary>Finds what a game has.</summary>
   public TextMarkup(GameText game)
   {
      fields = game.field?.names.Keys.ToList() ?? [];
      terms = game.field is null ? [] : terms_of(game.scripts);
      glyphs = game.page.names.Keys.ToList();
      placeholders = [.. fields, .. terms.Select(term => TERM_PREFIX + term)];
      others = [.. controls.Select(control => control.name), .. glyphs.Select(glyph => GLYPH_PREFIX + glyph)];
   }

   /// <summary>Every control, those with a code of their own first.</summary>
   public static IReadOnlyList<MarkupControl> controls => known_controls ??= read_controls();

   /// <summary>The game's placeholders.</summary>
   public IReadOnlyList<string> fields { get; }

   /// <summary>The game's terms.</summary>
   public IReadOnlyList<string> terms { get; }

   /// <summary>The code page's named characters.</summary>
   public IReadOnlyList<string> glyphs { get; }

   /// <summary>Every name, as it stands in braces.</summary>
   public IReadOnlyList<string> names =>
      [
         .. controls.Select(control => control.name), .. fields, .. terms.Select(term => TERM_PREFIX + term),
         .. glyphs.Select(glyph => GLYPH_PREFIX + glyph),
      ];

   /// <summary>What to color in a text.</summary>
   public List<TextSpan> spans(string text)
   {
      return in_braces().Matches(text).Select(match =>
      {
         string inner = match.Groups["inner"].Value;
         string name = inner.Split(':')[0];
         SpanKind kind = placeholders.Contains(inner) || placeholders.Contains(name) ? SpanKind.Name
            : others.Contains(name) || others.Contains(inner) ? SpanKind.Command : SpanKind.Error;
         return new TextSpan(match.Index, match.Length, kind);
      }).ToList();
   }

   /// <summary>What a tooltip says of a place in a text, or null.</summary>
   public string? help(string text, int at)
   {
      TextSpan? found = spans(text).Where(span => at >= span.start && at < span.start + span.length)
                                   .Select(span => (TextSpan?)span).FirstOrDefault();

      if (found is not TextSpan place)
      {
         return null;
      }

      string name = text.Substring(place.start + 1, place.length - 1 - 1).Split(':')[0];
      return place.kind == SpanKind.Error ? "the markup names no control, placeholder, term or glyph"
         : controls.FirstOrDefault(control => control.name == name)?.description;
   }

   /// <summary>A menu of everything, to put into a text.</summary>
   public List<MenuEntry> menu(Action<string> insert)
   {
      MenuEntry list(string title, IEnumerable<string> found)
      {
         return new MenuEntry(title)
         {
            entries = found.Select(name => new MenuEntry($"{{{name}}}", () => insert($"{{{name}}}"))).ToList(),
         };
      }

      List<MenuEntry> entries =
      [
         new MenuEntry("Controls")
         {
            entries = controls.Select(control => new MenuEntry(
               $"{control.markup}    {control.description}" +
               (control.widths.Count == 0 ? "" : $"  ({string.Join(", ", control.widths.Select(w => $"{w} B"))})"),
               () => insert(control.markup))).ToList(),
         },
         list("Placeholders", fields), list("Terms", terms.Select(term => TERM_PREFIX + term)),
         list("Named glyphs", glyphs.Select(glyph => GLYPH_PREFIX + glyph)),
      ];
      return entries.Where(entry => entry.entries.Count > 0).ToList();
   }

   private static List<MarkupControl> read_controls()
   {
      Dictionary<int, string> remarks = read_remarks();
      return
      [
         .. TextCodes.SIMPLE_CONTROLS.OrderBy(control => control.Value).Select(
            control => new MarkupControl(control.Key, control.Value, [], simple_controls[control.Key])),
         .. TextCodes.CONTROLS.OrderBy(control => control.Value.code).Select(
            control => new MarkupControl(control.Key, control.Value.code, control.Value.widths,
                                         remarks.GetValueOrDefault(control.Value.code, ""))),
      ];
   }

   /// <summary>What the engine's header says of each control.</summary>
   private static Dictionary<int, string> read_remarks()
   {
      Dictionary<int, string> found = [];
      string text;

      try
      {
         text = EngineFolder.path is string engine ? File.ReadAllText(Path.Combine(engine, HEADER)) : "";
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         return found;
      }

      foreach (string line in text.Split('\n').SkipWhile(line => !line.Contains(LIST_START)).Skip(1)
                                  .TakeWhile(line => !line.TrimStart().StartsWith(LIST_END, StringComparison.Ordinal)))
      {
         if (control_line().Match(line) is { Success: true } match)
         {
            found[int.Parse(match.Groups["code"].ValueSpan, NumberStyles.HexNumber, CultureInfo.InvariantCulture)] =
               match.Groups["remark"].Value.TrimEnd('.');
         }
      }

      return found;
   }

   private static List<string> terms_of(string? scripts)
   {
      try
      {
         return scripts is null ? [] : JsonText.load(scripts).child("terms")?.Keys.ToList() ?? [];
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException or DocumentError)
      {
         return [];
      }
   }

   [GeneratedRegex(@"\{(?<inner>[^{}]*)\}")]
   private static partial Regex in_braces();

   [GeneratedRegex(@"^\s*\w+,\s*///<\s*(?<code>[0-9A-Fa-f]{2})\b[^:]*:\s*(?<remark>.*?)\s*$")]
   private static partial Regex control_line();
}
