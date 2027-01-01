using Jade.Core.Bestiaries;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>What a creature of each entry's species holds when met without an owner.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class BestiaryHeldItemsTab(BestiaryPanel panel) : BestiaryTab(panel, "held_items", "Held items")
{
   private static readonly TableColumn[] columns = [new("Item"), new("Chance"), new("Share of the draw")];

   private string? chosen;

   /// <inheritdoc/>
   public override Node view(Bestiary bestiary)
   {
      chosen = choice_of(chosen, bestiary.entry_keys);
      IReadOnlyList<EntryItem>? items = chosen is null ? null : bestiary.held_items(chosen);
      return panes(
         new Column(new Label("Entries"), FormParts.list("held entries", entry_list(bestiary), chosen, key =>
         {
            chosen = key;
            panel.refresh();
         })),
         new Column(
            new Label("Unowned held items: what a creature of the entry's species holds when met without an owner " +
                      "(the " +
                      "battle data's species, Held items (unowned))"),
            new Table(columns, [.. (items ?? []).Select(IReadOnlyList<TableCell> (item) =>
                                   [item.item, item.chance_text, $"{item.share} of {bestiary.held_item_outcomes}"])])
            {
               key = "held items", weight = 1,
            },
            note(bestiary, items)));
   }

   private Label? note(Bestiary bestiary, IReadOnlyList<EntryItem>? items)
   {
      if (chosen is null || items?.Count > 0)
      {
         return null;
      }

      string text = bestiary.function(BestiaryFormat.HELD_ITEMS) is null
         ? "The bestiary declares no held items function (Add held items function above the tabs)."
         : items is null ? $"Not computed: {bestiary.compile().error}"
         : "The entry's species lists no unowned held items (or it has no species).";
      return new Label(text, TextStyle.Muted) { key = "held note" };
   }
}
