using Jade.Core.Bestiaries;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>The entries with their species and a column per parameter.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class BestiaryEntriesTab(BestiaryPanel panel) : BestiaryTab(panel, "entries", "Entries")
{
   private const int KEY_COLUMN = 1;
   private const int SPECIES_COLUMN = 2;
   private const int FIXED_COLUMNS = 3;

   private string? chosen;
   private string? chosen_parameter;

   /// <inheritdoc/>
   public override Node view(Bestiary bestiary)
   {
      List<string> keys = bestiary.entry_keys;
      chosen = chosen is not null && keys.Contains(chosen) ? chosen : null;
      List<JsonObject> parameters = bestiary.parameters;
      IReadOnlyList<string> species = [BestiaryTexts.NONE, .. bestiary.species_names()];
      Table table = new(
         [
            new("#"), new("Key", CellKind.Text), new("Species", CellKind.Choice) { options = species },
            .. parameters.Select(p => column(bestiary, p, species)),
         ],
         [.. bestiary.entries.Select((entry, i) => row(bestiary, entry, i, parameters))])
      {
         key = "entries", weight = 1, selected_row = chosen is null ? -1 : keys.IndexOf(chosen),
         select = (row, column) => choose(bestiary, row, column),
         commit = (row, column, text) => commit(bestiary, row, column, text),
         tip = "Double-click a cell to edit it. A value in brackets is the parameter's default; save parameters get " +
               "their values from play",
      };
      return new Column(
         table, flag_checks(bestiary),
         new Row(
         [
            new Button("Add entry",
                       () => panel.start(() => add(bestiary))) { tip = "A new entry after the chosen one" },
            new Button("Remove", () => change_chosen("Remove entry", "entry", chosen, (b, key) => b.remove_entry(key)))
            {
               tip = "Its values and its places in the dexes go",
            },
            .. movers("entry", by => change_chosen("Move entry", "entry", chosen, (b, key) => b.move_entry(key, by)),
                      "Its number in the bestiary's order"),
            new Button("Fill from species", () => panel.change("Fill entries", b => b.fill_entries()))
            {
               tip = "An entry for every species of the battle data no entry has",
            },
            new Button("Clear value", clear) { tip = "The chosen entry takes the parameter's default" },
         ])
         {
            wraps = true,
         })
      {
         weight = 1,
      };
   }

   private static TableColumn column(Bestiary bestiary, JsonObject parameter, IReadOnlyList<string> species)
   {
      string? kind = parameter.text("kind");
      IReadOnlyList<string>? options = kind switch
      {
         BestiaryFormat.CHOICE => [.. (parameter.array("choices") ?? []).OfType<string>()],
         BestiaryFormat.SPECIES => species,
         BestiaryFormat.AREA => [BestiaryTexts.NONE, .. bestiary.area_names],
         _ => null,
      };
      return new TableColumn($"{text_of(parameter, "name")} ({kind})",
                             options is null ? CellKind.Text : CellKind.Choice)
      {
         options = options ?? [],
         tip = kind == BestiaryFormat.LIST ? "Items separated by commas (a list of flags: a+b, c)" : null,
      };
   }

   private static List<TableCell> row(Bestiary bestiary, JsonObject entry, int index, List<JsonObject> parameters)
   {
      string key = text_of(entry, "key");
      return
      [
         $"{index + 1}", new(key) { tip = "Rename: its dexes and values follow" },
         entry.text("species") is { Length: > 0 } species ? species : BestiaryTexts.NONE,
         .. parameters.Select(parameter =>
         {
            string text = bestiary.shown_value(key, text_of(parameter, "name"));
            return parameter.text("storage") == BestiaryFormat.SAVE
               ? new TableCell($"(save) {text}".Trim())
               {
                  enabled = false, tip = "values come from play; a new game starts at the default",
               }
               : new TableCell(text);
         }),
      ];
   }

   /// <summary>Ticks for the chosen cell when its parameter is flags.</summary>
   private Row? flag_checks(Bestiary bestiary)
   {
      if (chosen is not string key || chosen_parameter is not string name ||
          bestiary.parameters.Find(p => p.text("name") == name) is not JsonObject parameter ||
          parameter.text("kind") != BestiaryFormat.FLAGS || parameter.text("storage") == BestiaryFormat.SAVE)
      {
         return null;
      }

      List<string> on =
         ((bestiary.value(key, name) ?? parameter.get("default")) as JsonArray ?? []).OfType<string>().ToList();
      return FormParts.checks("flags", [.. (parameter.array("flags") ?? []).OfType<string>()], on,
                              ticked => set_value(key, name, new JsonArray(ticked)));
   }

   private void choose(Bestiary bestiary, int row, int column)
   {
      chosen = bestiary.entry_keys.ElementAtOrDefault(row);
      chosen_parameter = bestiary.parameters.ElementAtOrDefault(column - FIXED_COLUMNS)?.text("name");
      panel.refresh();
   }

   private void commit(Bestiary bestiary, int row, int column, string text)
   {
      if (bestiary.entry_keys.ElementAtOrDefault(row) is not string key)
      {
         return;
      }

      if (column == KEY_COLUMN)
      {
         if (text != key && panel.change("Rename entry", b => b.set_entry(key, text)) && chosen == key)
         {
            chosen = text.Trim();
            panel.refresh();
         }
      }
      else if (column == SPECIES_COLUMN)
      {
         bool is_none = text == BestiaryTexts.NONE;
         panel.change("Entry species", b => b.set_entry(key, null, is_none ? null : text, is_none));
      }
      else if (bestiary.parameters.ElementAtOrDefault(column - FIXED_COLUMNS) is JsonObject parameter)
      {
         commit_value(bestiary, key, parameter, text);
      }
   }

   private void commit_value(Bestiary bestiary, string key, JsonObject parameter, string text)
   {
      string name = text_of(parameter, "name");

      // A default is shown in brackets; typing inside them means the value.
      if (bestiary.value(key, name) is null && parameter.get("default") is not null && text.StartsWith('(') &&
          text.EndsWith(')'))
      {
         text = text[1..^1];
      }

      if (parameter.text("kind") is BestiaryFormat.SPECIES or BestiaryFormat.AREA && text == BestiaryTexts.NONE)
      {
         set_value(key, name, null);
         return;
      }

      try
      {
         set_value(key, name, BestiaryTexts.parse_value(parameter, text));
      }
      catch (Documents.DocumentError e)
      {
         panel.refresh();
         panel.tell($"{name}: {e.Message}");
      }
   }

   private bool set_value(string key, string parameter, object? value)
   {
      return panel.change($"{key} {parameter}", b => b.set_value(key, parameter, value));
   }

   private void clear()
   {
      if (chosen is string key && chosen_parameter is string parameter)
      {
         set_value(key, parameter, null);
      }
      else
      {
         panel.explain_missing("Clear value", "parameter cell");
      }
   }

   private async Task add(Bestiary bestiary)
   {
      if (await ask("Add entry", "Key of the new entry:") is string key)
      {
         int at = chosen is null ? -1 : bestiary.entry_keys.IndexOf(chosen);
         panel.change("Add entry", b => b.add_entry(key, null, at < 0 ? null : at + 1));
      }
   }
}
