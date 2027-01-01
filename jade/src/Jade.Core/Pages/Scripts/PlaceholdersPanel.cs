using System.Globalization;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Scripts;

namespace Jade.Core.Pages.Scripts;

/// <summary>The placeholders and terms of the scripts' texts, beside the sources.</summary>
/// <param name="page">The Scripts page.</param>
public sealed class PlaceholdersPanel(ScriptsPage page) : PagePanel
{
   private const int NAME_COLUMN = 0;
   private const int KIND_COLUMN = 1;
   private const int VALUE_COLUMN = 2;
   private const int EXTRA_COLUMN = 3;
   private const int WORD_COLUMN = 1;
   private const int PLURAL_COLUMN = 2;

   private string? selected;
   private string? selected_term;
   private Placeholders? model;

   /// <inheritdoc/>
   public override string id => "placeholders";

   /// <inheritdoc/>
   public override string title => "Placeholders";

   /// <inheritdoc/>
   public override Document? undo_document => page.project?.manifest;

   /// <summary>The placeholders of the open scripts.</summary>
   internal Placeholders? placeholders => page.project is null ? null
      : model = model?.belongs_to(page.project) == true ? model : new Placeholders(page.project);

   /// <inheritdoc/>
   public override Node view()
   {
      if (placeholders is not Placeholders all)
      {
         return new Label("No scripts are open.");
      }

      List<PlaceholderRow> rows = all.rows();
      List<TermRow> terms = all.terms();
      string? problem = all.problem;
      selected = rows.Any(row => row.name == selected) ? selected : null;
      selected_term = terms.Any(term => term.concept == selected_term) ? selected_term : null;
      return new Column(
         new Check("Field texts are markup ({name}, {prompt}, {@term})", all.is_declared,
                   on => attempt(() => all.set_markup(on))),
         placeholder_table(all, rows) with { weight = 1 },
         new Row(new Button("Add...", () => attempt(() => ask_placeholder(all)))
                 {
                    tip = "Declare a placeholder (a name slot)",
                 },
                 new Button("Remove", () => attempt(() => all.remove(selected!)))
                 {
                    tip = "Remove the selected one (no text may use it)", enabled = selected is not null,
                 },
                 new Button("Up", () => attempt(() => all.move(selected!, -1))) { enabled = selected is not null },
                 new Button("Down", () => attempt(() => all.move(selected!, 1))) { enabled = selected is not null })
         {
            wraps = true,
         },
         new Label("Terms (fixed words: {@concept}, term bindings)"),
         term_table(all, terms) with { weight = 1 },
         new Row(new Button("Add term...", () => attempt(() => ask_term(all))),
                 new Button("Remove term", () => attempt(() => all.remove_term(selected_term!)))
                 {
                    tip = "Remove the selected term (nothing may use it)", enabled = selected_term is not null,
                 }),
         new Label(problem ?? $"{rows.Count} placeholder(s), {terms.Count} term(s)",
                   problem is null ? TextStyle.Normal : TextStyle.Error));
   }

   private Table placeholder_table(Placeholders all, List<PlaceholderRow> rows)
   {
      List<TableColumn> columns =
      [
         new("Placeholder", CellKind.Text), new("Bound to", CellKind.Choice) { options = Placeholders.kinds },
         new("Value", CellKind.Text), new("Form / slot", CellKind.Text), new("Prints (cells)"), new("Uses"),
      ];
      return new Table(columns, rows.Select(IReadOnlyList<TableCell> (row) =>
      [
         row.name, row.kind ?? "", text_of(row.value), extra_text(row.extra), row.cells?.ToString() ?? "",
         row.uses.ToString(),
      ]).ToList())
      {
         key = "placeholders", selected_row = rows.FindIndex(row => row.name == selected),
         select = (row, _) =>
         {
            selected = rows[row].name;
            refresh();
         },
         commit = (row, column, text) => attempt(() => change(all, rows[row], column, text)),
      };
   }

   private Table term_table(Placeholders all, List<TermRow> terms)
   {
      List<TableColumn> columns =
      [
         new("Concept"), new("Word", CellKind.Text), new("Plural", CellKind.Text), new("Bound by"), new("Uses"),
      ];
      return new Table(columns, terms.Select(IReadOnlyList<TableCell> (term) =>
      [
         term.concept, term.one ?? "", term.many ?? "", string.Join(", ", term.bindings.Select(name => $"{{{name}}}")),
         term.uses.ToString(),
      ]).ToList())
      {
         key = "terms", selected_row = terms.FindIndex(term => term.concept == selected_term),
         select = (row, _) =>
         {
            selected_term = terms[row].concept;
            refresh();
         },
         commit = (row, column, text) => attempt(() =>
         {
            TermRow term = terms[row];
            string plural = (column == PLURAL_COLUMN ? text : term.many ?? "").Trim();
            all.set_term(term.concept, column == WORD_COLUMN ? text : term.one ?? "", plural);
         }),
      };
   }

   private void change(Placeholders all, PlaceholderRow row, int column, string text)
   {
      switch (column)
      {
         case NAME_COLUMN:
            if (text.Trim() != row.name)
            {
               all.rename(row.name, text);
               selected = text.Trim();
            }

            break;

         case KIND_COLUMN:
            all.bind(row.name, text, value_of(text, text_of(row.value)));
            break;

         case VALUE_COLUMN:
            all.bind(row.name, row.kind ?? "", value_of(row.kind, text), row.extra);
            break;

         case EXTRA_COLUMN:
            all.bind(row.name, row.kind ?? "", row.value, extra_of(row.kind ?? "", text));
            break;
      }
   }

   private async Task ask_placeholder(Placeholders all)
   {
      if (await host.ask_text("Add placeholder", "Name (lower case):") is string name)
      {
         all.add(name, Placeholders.NAME_KIND, (long)Placeholders.max_name_length);
         selected = name.Trim();
      }
   }

   private async Task ask_term(Placeholders all)
   {
      if (await host.ask_text("Add term", "Concept (lower case):") is string concept &&
          await host.ask_text("Add term", $"Word for {concept}:") is string word)
      {
         all.set_term(concept, word);
         selected_term = concept.Trim();
      }
   }

   private static string text_of(object? value) => value as string ?? (value is null ? "" : JsonText.repr(value));

   private static object value_of(string? kind, string text)
   {
      return kind == Placeholders.NAME_KIND ? number_or_text(text.Trim()) : text.Trim();
   }

   private static object number_or_text(string text)
   {
      return text.All(char.IsAsciiDigit) &&
             long.TryParse(text, NumberStyles.None, CultureInfo.InvariantCulture, out long number) ? number : text;
   }

   private static string extra_text(JsonObject extra)
   {
      return string.Join(", ", extra.Select(entry => $"{entry.Key} {text_of(entry.Value)}"));
   }

   /// <summary>The other keys of a binding as they are typed: "slot 2" or just "2".</summary>
   private static JsonObject extra_of(string kind, string text)
   {
      JsonObject found = [];

      foreach (string part in text.Split(',', StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries))
      {
         string[] words = part.Split(' ', StringSplitOptions.RemoveEmptyEntries);
         found[words.Length > 1 ? words[0] : Placeholders.extra_key(kind) ?? ""] = number_or_text(words[^1]);
      }

      return found;
   }
}
