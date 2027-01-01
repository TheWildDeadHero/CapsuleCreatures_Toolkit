using Jade.Core.Bestiaries;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>The dexes, each its own numbering of the entries.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class BestiaryDexesTab(BestiaryPanel panel) : BestiaryTab(panel, "dexes", "Dexes")
{
   private string? chosen;
   private string? chosen_entry;
   private string? chosen_missing;

   /// <inheritdoc/>
   public override Node view(Bestiary bestiary)
   {
      List<string> names = Bestiary.names(bestiary.dexes);
      chosen = choice_of(chosen, names);
      return panes(
         new Column(
            new Label("Dexes (each its own numbering)"),
            FormParts.list("dexes", names.Select(name => new ListEntry(name, name)), chosen, name =>
            {
               chosen = name;
               panel.refresh();
            }),
            new Row(
            [
               new Button("Add", () => panel.start(add)) { key = "add dex", tip = "A new dex of every entry" },
               new Button("Rename", () => panel.start(rename)) { key = "rename dex" },
               new Button("Remove", () => change_chosen("Remove dex", "dex", chosen, (b, name) => b.remove_dex(name)))
               {
                  key = "remove dex", tip = "A bestiary keeps at least one",
               },
               .. movers("dex", by => change_chosen("Move dex", "dex", chosen, (b, name) => b.move_dex(name, by))),
            ])
            {
               wraps = true,
            }),
         entries_of(bestiary));
   }

   private Column entries_of(Bestiary bestiary)
   {
      List<string> listed = chosen is null ? [] : bestiary.dex_entries(chosen);
      List<string> missing = chosen is null ? [] : bestiary.entry_keys.Except(listed).ToList();
      chosen_entry = chosen_entry is not null && listed.Contains(chosen_entry) ? chosen_entry : null;
      chosen_missing = choice_of(chosen_missing, missing);
      Dictionary<string, string?> species = bestiary.entries.DistinctBy(e => text_of(e, "key"))
                                                            .ToDictionary(e => text_of(e, "key"),
                                                                          e => e.text("species"));
      return new Column(
         new Check("Numbers every entry, in the bestiary's order",
                   chosen is not null && bestiary.has_all_entries(chosen),
                   number_all),
         FormParts.list("dex entries", listed.Select((key, i) => new ListEntry(
                           key, $"{i + 1}. {key}{in_brackets(species.GetValueOrDefault(key))}")), chosen_entry, key =>
         {
            chosen_entry = key;
            panel.refresh();
         }),
         new Row(Choice.of(null, missing, chosen_missing, key => chosen_missing = key) with { key = "missing",
                                                                                             weight = 1 },
                 new Button("Add to dex", add_entry) { tip = "Numbers it after the chosen entry" }),
         new Row(
         [
            .. movers("dex entry", by => change_entry("Move in dex", (b, dex, key) => b.move_in_dex(dex, key, by)),
                      "Its number in this dex"),
            new Button("Take out", () => change_entry("Take out of dex", (b, dex, key) => b.remove_from_dex(dex, key)))
            {
               tip = "This dex no longer numbers it",
            },
         ]));
   }

   private void number_all(bool on)
   {
      if (chosen is not string name)
      {
         panel.explain_missing("Number every entry", "dex");
         panel.refresh();
         return;
      }

      panel.change($"Dex {name}", b => b.set_dex(name, on ? null : b.dex_entries(name)));
   }

   private async Task add()
   {
      if (await ask("Add dex", "Name of the new dex:") is string name && panel.change("Add dex", b => b.add_dex(name)))
      {
         chosen = name;
      }
   }

   private async Task rename()
   {
      if (chosen is not string old)
      {
         panel.explain_missing("Rename dex", "dex");
      }
      else if (await ask("Rename dex", "New name:", old) is string name &&
               panel.change("Rename dex", b => b.rename_dex(old, name)))
      {
         chosen = name;
      }
   }

   private void add_entry()
   {
      if (chosen is not string name || chosen_missing is not string key)
      {
         panel.explain_missing("Add to dex", chosen is null ? "dex" : "entry outside the dex");
         return;
      }

      panel.change("Add to dex", b =>
      {
         int after = chosen_entry is null ? -1 : b.dex_entries(name).IndexOf(chosen_entry);
         b.add_to_dex(name, key, after < 0 ? null : after + 1);
      });
   }

   private void change_entry(string action, Action<Bestiary, string, string> change)
   {
      if (chosen is string name && chosen_entry is string key)
      {
         panel.change(action, b => change(b, name, key));
      }
      else
      {
         panel.explain_missing(action, "dex entry");
      }
   }
}
