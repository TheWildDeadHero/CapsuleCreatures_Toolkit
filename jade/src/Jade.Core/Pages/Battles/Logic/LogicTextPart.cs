using System.Text.RegularExpressions;
using Jade.Core.Battles;
using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>An effect source as text, with what is wrong with the logic.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed partial class LogicTextPart(EffectsPanel panel)
{
   private static readonly HashSet<string> keywords =
      [.. EffectActions.STATEMENT_WORDS, .. LogicCatalog.MODES, .. EffectHooks.OWNER_KINDS.Keys];
   private static readonly HashSet<string> commands = [.. EffectActions.ALL.Keys, .. EffectActions.FUNCTIONS.Keys];
   private static readonly HashSet<string> names =
      [.. EffectHooks.HOOKS.Select(one => one.name), .. LogicCatalog.CONTEXT];

   private int line;
   private int request;

   /// <summary>Scrolls to a line; 0 stays.</summary>
   public void go_to(int number)
   {
      if (number > 0)
      {
         line = number;
         request++;
      }
   }

   /// <summary>The text and the list of messages.</summary>
   public Node node(BattleProject battle, IReadOnlyList<LogicProblem> problems)
   {
      if (panel.file is not string file)
      {
         return new Label("The battle has no effect source yet (Add logic starts one).");
      }

      Document source = battle.effect_source(file);
      List<string> words = LogicCatalog.words(battle).Concat(EffectActions.ALL.Keys)
         .Concat(EffectActions.STATEMENT_WORDS).Distinct().Order(StringComparer.Ordinal).ToList();
      List<LogicProblem> here = problems.Where(one => one.file == file && one.line > 0).ToList();
      return new Split(false,
         new Column(new Label(file, TextStyle.Muted),
                    new CodeField(source.data.text("text") ?? "", text => commit(file, text),
                                  text => colors(text, here))
                    {
                       key = file, weight = 1, goto_line = line, goto_request = request,
                       complete = (text, at) => complete(text, at, words),
                    }) { weight = 4 },
         new EntryList(problems.Index().Select(one => new ListEntry($"{one.Index}", one.Item.ToString())
         {
            style = one.Item.is_error ? TextStyle.Error : TextStyle.Warning,
         }).ToList(), null, id => open(problems[int.Parse(id, System.Globalization.CultureInfo.InvariantCulture)]))
         {
            key = "logic messages", weight = 1,
         });
   }

   /// <summary>What to color in a source.</summary>
   internal static List<TextSpan> colors(string text, IReadOnlyList<LogicProblem> problems)
   {
      List<TextSpan> spans = [];

      foreach (Match token in tokens().Matches(text))
      {
         SpanKind? kind = token.Value[0] switch
         {
            '#' => SpanKind.Comment, '"' => SpanKind.Text, >= '0' and <= '9' => SpanKind.Number,
            _ => keywords.Contains(token.Value) ? SpanKind.Keyword : commands.Contains(token.Value) ? SpanKind.Command
               : names.Contains(token.Value) ? SpanKind.Name : null,
         };

         if (kind is SpanKind known)
         {
            spans.Add(new TextSpan(token.Index, token.Length, known));
         }
      }

      int[] lines = [0, .. text.Index().Where(one => one.Item == '\n').Select(one => one.Index + 1)];

      foreach (LogicProblem one in problems.Where(one => one.is_error && one.line <= lines.Length))
      {
         int start = Math.Min(lines[one.line - 1] + Math.Max(one.column - 1, 0), text.Length);
         int length = tokens().Match(text, start) is { Success: true } token && token.Index == start ? token.Length : 1;
         spans.Add(new TextSpan(start, Math.Min(length, text.Length - start), SpanKind.Error));
      }

      return spans;
   }

   private static (int start, IReadOnlyList<string> words) complete(string text, int at, List<string> words)
   {
      int start = at;

      while (start > 0 && (char.IsAsciiLetterOrDigit(text[start - 1]) || text[start - 1] is '_' or '.'))
      {
         start--;
      }

      string typed = text[start..at];
      return (start, typed.Length == 0 ? []
                 : words.Where(one => one.StartsWith(typed, StringComparison.OrdinalIgnoreCase)).ToList());
   }

   private void open(LogicProblem problem) => panel.open_text(problem.file, problem.line);

   private void commit(string file, string text)
   {
      panel.edit("Edit logic text", () => LogicOwners.write(panel.project.effect_source(file), text,
                                                            "Edit logic text"));
   }

   [GeneratedRegex(@"#[^\n]*|""(?:[^""\\\n]|\\.)*""?|[A-Za-z_][A-Za-z0-9_]*|0[xX][0-9A-Fa-f]+|[0-9]+(?:\.[0-9]+)?",
                   RegexOptions.CultureInvariant)]
   private static partial Regex tokens();
}
