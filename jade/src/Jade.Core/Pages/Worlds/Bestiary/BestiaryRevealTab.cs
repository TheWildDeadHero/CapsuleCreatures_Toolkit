using Jade.Core.Bestiaries;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>Which parameters an entry shows, by what the player knows of it and its counters.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class BestiaryRevealTab(BestiaryPanel panel) : BestiaryTab(panel, "reveal", "Reveal")
{
   private const string ANY_ENTRY = "(any entry)";
   private const string NEW_RULE_WHEN = "seen";

   private static readonly TableColumn[] columns = [new("#"), new("Shows"), new("When")];

   private readonly Draft<Typed> draft = new();
   private int chosen;
   private string state = Bestiary.dex_states[0];
   private string counters = "";
   private string entry = ANY_ENTRY;

   /// <inheritdoc/>
   public override Node view(Bestiary bestiary)
   {
      return panes(rules(bestiary), new Scroll(new Column(rule_form(bestiary), preview(bestiary))), 1);
   }

   private Column rules(Bestiary bestiary)
   {
      List<JsonObject> rules = bestiary.reveal_rules;
      chosen = Math.Clamp(chosen, 0, Math.Max(0, rules.Count - 1));
      return new Column(
         new Label("Rules (one naming a parameter shows it when its condition holds; rules naming the same one are " +
                   "alternatives)"),
         new Table(columns, [.. rules.Select(IReadOnlyList<TableCell> (rule, i) =>
                                [$"{i + 1}", string.Join(", ", shown_by(rule)),
                                 BestiaryTexts.format_when(rule.get("when"))])])
         {
            key = "rules", weight = 1, selected_row = rules.Count == 0 ? -1 : chosen,
            select = (row, _) =>
            {
               chosen = row;
               panel.refresh();
            },
         },
         new Row(
         [
            new Button("Add rule", () => add(bestiary)) { tip = "Shows the checked parameters once seen" },
            new Button("Remove",
                       () => change_rule("Remove rule", (b, rule) => b.remove_rule(rule))) { key = "remove rule" },
            .. movers("rule", by => change_rule("Move rule", (b, rule) => chosen = b.move_rule(rule, by))),
         ]),
         bestiary.function(BestiaryFormat.REVEAL) is not null
            ? null
            : new Button("Add reveal function", () => panel.change(
                            "Add reveal function", b => b.add_function(BestiaryFormat.REVEAL, BestiaryFormat.REVEAL)))
            {
               tip = "Which parameters an entry shows by its dex state and counters",
            });
   }

   private static IEnumerable<string> shown_by(JsonObject? rule) => rule?.array("params")?.OfType<string>() ?? [];

   private Typed typed_of(Bestiary bestiary)
   {
      JsonObject? rule = bestiary.reveal_rules.ElementAtOrDefault(chosen);
      return draft.of($"{chosen}", rule, () => new Typed
      {
         shown = [.. shown_by(rule)], when = rule is null ? "" : BestiaryTexts.format_when(rule.get("when")),
      });
   }

   private Column rule_form(Bestiary bestiary)
   {
      Typed typed = typed_of(bestiary);
      string names = bestiary.counters.Count > 0 ? string.Join(", ", bestiary.counters) : "none declared";
      string level = bestiary.function(BestiaryFormat.RESEARCH) is null
         ? ""
         : "; research_level>=N asks the entry's research level";
      return new Column(
         new Label("The chosen rule shows"),
         FormParts.checks("subjects", bestiary.subjects, typed.shown, ticked =>
         {
            typed.shown = [.. ticked];
            panel.refresh();
         }),
         new TextField("When", typed.when, text => typed.when = text)
         {
            placeholder = "seen | caught | COUNTER>=N | research_level>=N, joined with ',' (all must hold)",
         },
         new Label($"Counters (save numbers): {names}{level}", TextStyle.Muted) { key = "counters note" },
         new Row(new Button("Apply", () => apply(bestiary)) { tip = "Store the rule's parameters and condition" }));
   }

   private Column preview(Bestiary bestiary)
   {
      List<string> entries = [ANY_ENTRY, .. bestiary.entry_keys];
      entry = choice_of(entry, entries)!;
      return new Column(
         Choice.of("Preview: an entry", Bestiary.dex_states, state, picked =>
         {
            state = picked;
            panel.refresh();
         }),
         new TextField("Counters", counters, text =>
         {
            counters = text;
            panel.refresh();
         }) { placeholder = "COUNTER=N, ..." },
         Choice.of("Research of", entries, entry, picked =>
         {
            entry = picked;
            panel.refresh();
         }),
         new Label(preview_text(bestiary)) { key = "reveal preview" },
         bestiary.function(BestiaryFormat.REVEAL) is not null
            ? null
            : new Label("The bestiary declares no reveal function: every parameter shows (Add reveal function).",
                        TextStyle.Muted) { key = "reveal note" });
   }

   private string preview_text(Bestiary bestiary)
   {
      try
      {
         List<(string name, bool shows)> parts = bestiary.reveal_preview(state, BestiaryTexts.parse_counters(counters),
                                                                         entry == ANY_ENTRY ? null : entry);

         string named(bool shows)
         {
            string names = string.Join(", ", parts.Where(p => p.shows == shows).Select(p => p.name));
            return names.Length > 0 ? names : "-";
         }

         return $"Shows: {named(true)}\nHides: {named(false)}";
      }
      catch (DocumentError e)
      {
         return e.Message;
      }
   }

   private void change_rule(string action, Action<Bestiary, int> change)
   {
      if (panel.current?.reveal_rules is not { Count: > 0 })
      {
         panel.explain_missing(action, "rule");
         return;
      }

      int rule = chosen;
      panel.change(action, b => change(b, rule));
   }

   private void apply(Bestiary bestiary)
   {
      Typed typed = typed_of(bestiary);
      change_rule("Reveal rule", (b, rule) => b.set_rule(rule, typed.shown, BestiaryTexts.parse_when(typed.when)));
   }

   private void add(Bestiary bestiary)
   {
      if (bestiary.function(BestiaryFormat.REVEAL) is null)
      {
         panel.tell("Add rule: the bestiary declares no reveal function");
         return;
      }

      List<string> shown = typed_of(bestiary).shown;
      int added = -1;

      if (panel.change("Add reveal rule", b => added = b.add_rule(shown.Count > 0 ? shown : b.subjects.Take(1).ToList(),
                                                                  BestiaryTexts.parse_when(NEW_RULE_WHEN))))
      {
         chosen = added;
         panel.refresh();
      }
   }

   /// <summary>The rule's form as typed.</summary>
   private sealed class Typed
   {
      /// <summary>What it shows.</summary>
      public required List<string> shown { get; set; }

      /// <summary>Its condition.</summary>
      public required string when { get; set; }
   }
}
