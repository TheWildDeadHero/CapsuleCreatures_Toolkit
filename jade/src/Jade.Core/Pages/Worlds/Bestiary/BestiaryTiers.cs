using Jade.Core.Bestiaries;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>The spawn-rarity tiers, most common first.</summary>
/// <param name="panel">The panel they are on.</param>
internal sealed class BestiaryTiers(BestiaryPanel panel) : BestiaryTab(panel, "tiers", "Tiers")
{
   private static readonly TableColumn[] columns =
      [new("Tier", CellKind.Text), new("From (least share of a table)", CellKind.Text)];

   private static readonly (byte r, byte g, byte b)[] colors =
      [(40, 170, 70), (230, 180, 30), (220, 90, 40), (170, 60, 190), (60, 120, 230)];

   private string? chosen;

   /// <summary>The color of a map in the habitat without a tier.</summary>
   public static (byte r, byte g, byte b) listed_color => (80, 160, 220);

   /// <summary>A tier's color.</summary>
   /// <param name="tier">Its position, or null for a map in the habitat without one.</param>
   public static (byte r, byte g, byte b) color_of(int? tier) => tier is int i ? colors[i % colors.Length]
      : listed_color;

   /// <inheritdoc/>
   public override Node view(Bestiary bestiary)
   {
      List<JsonObject> tiers = bestiary.tiers;
      List<string> names = Bestiary.names(tiers);
      chosen = chosen is not null && names.Contains(chosen) ? chosen : null;
      return new Column(
         new Label("Spawn-rarity tiers, most common first. A species' share of a table is its weight over the " +
                   "table's " +
                   "(its best over the conditions its entries need; the best of the area's tables by one method). " +
                   "Shares: 20%, 1/5, 0.2 or 0."),
         new Table(columns, [.. tiers.Select((tier, i) => row(tier, i))])
         {
            key = "tiers", weight = 1, selected_row = chosen is null ? -1 : names.IndexOf(chosen),
            select = (row, _) =>
            {
               chosen = names.ElementAtOrDefault(row);
               panel.refresh();
            },
            commit = (row, column, text) => edit(names[row], column, text),
         },
         new Row(
         [
            new Button("Add tier...", () => panel.start(add)) { tip = "A tier after the last (the rarest)" },
            new Button("Remove", () => change_chosen("Remove tier", "tier", chosen, (b, name) => b.remove_tier(name)))
            {
               key = "remove tier",
            },
            .. movers("tier", by => change_chosen("Move tier", "tier", chosen, (b, name) => b.move_tier(name, by)),
                      "More common", "Rarer"),
            new Button("Clear", () => panel.change("Clear tiers", b => b.clear_tiers()))
            {
               tip = "No tiers: the records have none",
            },
         ]),
         new Label(bestiary.function(BestiaryFormat.HABITAT) is null ? "The bestiary declares no habitat function."
                 : tiers.Count == 0 ? "No tiers: the habitat's records carry none (Add tier...)." : "", TextStyle.Muted)
         {
            key = "tiers note",
         })
      {
         weight = 1,
      };
   }

   private static List<TableCell> row(JsonObject tier, int index)
   {
      (byte r, byte g, byte b) = color_of(index);
      return
      [
         new(text_of(tier, "name")) { background = $"#{r:x2}{g:x2}{b:x2}" },
            BestiaryTexts.format_share(tier.get("min")),
      ];
   }

   private void edit(string name, int column, string text)
   {
      if (column == 0)
      {
         if (panel.change($"Tier {name}", b => b.set_tier(name, text)) && chosen == name)
         {
            chosen = text.Trim();
            panel.refresh();
         }
      }
      else
      {
         panel.change($"Tier {name}", b => b.set_tier(name, least: BestiaryTexts.parse_share(text)));
      }
   }

   private async Task add()
   {
      if (await ask("Add tier", "Tier name:") is string name &&
          await ask("Add tier", $"Least share of a table for {name} (20%, 1/5, 0.2 or 0):", "0") is string least)
      {
         panel.change($"Add tier {name}", b => b.add_tier(name, BestiaryTexts.parse_share(least)));
      }
   }
}
