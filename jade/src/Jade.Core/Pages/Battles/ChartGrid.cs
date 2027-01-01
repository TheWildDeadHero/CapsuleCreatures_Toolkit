using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles;

/// <summary>The type chart as a grid to click in: attackers down, defenders across.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class ChartGrid(BattlePanel panel)
{
   private const string NEXT = "(the next tier)";
   private const string BEFORE = "(the tier before)";
   private const string ZERO_SHADE = "#c0c0c0";
   private const string KO_SHADE = "#f0a0f0";
   private const string ZERO = "zero";
   private const string KO = "ko";

   private static readonly string[] above_shades = ["#bfe8bf", "#8fd88f", "#60c060"];
   private static readonly string[] below_shades = ["#f0d0c0", "#e8b0a0", "#d89080"];

   private string brush = NEXT;

   /// <summary>The grid, and what a click sets.</summary>
   public Node node(BattleProject battle)
   {
      List<string> types = Chart.type_names(battle);
      List<string> tiers = Chart.tier_names(battle);
      brush = brush == BEFORE || tiers.Contains(brush) ? brush : NEXT;
      return new Column(
         Fields.row(Fields.choice("A click sets", [NEXT, BEFORE, .. tiers], brush, choice =>
         {
            brush = choice;
            panel.refresh();
         })),
         grid(battle, types)) { weight = 1 };
   }

   /// <summary>The colour of a tier's cells: its own, or one that tells strong from weak.</summary>
   public static string? shade_of(TierRow tier)
   {
      if (tier.shade is not null || tier.kind is ZERO or KO)
      {
         return tier.shade ?? (tier.kind == ZERO ? ZERO_SHADE : KO_SHADE);
      }

      if (tier.factor is null or 1)
      {
         return null;
      }

      string[] shades = tier.factor > 1 ? above_shades : below_shades;
      int steps = Math.Abs(tier.exponent ?? 1);
      return shades[Math.Clamp(steps, 1, shades.Length) - 1];
   }

   private Table grid(BattleProject battle, List<string> types)
   {
      string? usual = Chart.default_tier(battle);
      Dictionary<string, string?> shades = Chart.tiers(battle).Where(one => one.name is not null)
                                                .DistinctBy(one => one.name).ToDictionary(one => one.name!, shade_of);
      return new Table([new TableColumn(""), .. types.Select(type => new TableColumn(type))],
                       types.Select(IReadOnlyList<TableCell> (attacker) =>
                                       [attacker, .. types.Select(defender => cell(attacker, defender))]).ToList())
      {
         key = "chart", weight = 1,
         select = (row, column) =>
         {
            if (column > 0)
            {
               click(types[row], types[column - 1]);
            }
         },
      };

      TableCell cell(string attacker, string defender)
      {
         string tier = Fields.shown(Chart.matchup(battle, attacker, defender));
         return new TableCell(tier == usual ? "" : tier)
         {
            background = shades.GetValueOrDefault(tier),
            tip = $"{attacker} attacking {defender}: {tier}{(shades.ContainsKey(tier) ? "" : " (no such tier)")}",
         };
      }
   }

   private void click(string attacker, string defender)
   {
      BattleProject battle = panel.project;

      if (Chart.tier_names(battle).Count > 0)
      {
         string tier = brush == NEXT ? Chart.step_tier(battle, attacker, defender, 1)
            : brush == BEFORE ? Chart.step_tier(battle, attacker, defender, -1) : brush;
         panel.edit("Type chart", () => Chart.set_matchup(battle, attacker, defender, tier));
      }
   }
}
