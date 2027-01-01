using Jade.Core.Battles;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>The types and what they do to each other.</summary>
internal sealed class TypesPanel : EntryPanel
{
   private readonly ChartGrid chart;

   /// <summary>Makes the panel.</summary>
   public TypesPanel(BattlePage page) : base(page, BattleKinds.TYPES) => chart = new ChartGrid(this);

   /// <inheritdoc/>
   public override string id => "types";

   /// <inheritdoc/>
   public override string title => "Types";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Split(false, base.build(battle), new Column(
         Fields.note("Type chart: rows attack, columns defend; a cell shows its tier (blank: the default; tiers: " +
                     "Structure > Tiers & Chart)."),
         chart.node(battle)) { weight = 1 });
   }

   /// <inheritdoc/>
   protected override Node form(BattleProject battle, string name, JsonObject entry)
   {
      return Fields.number("Color index", entry.get("color", 0L), 0, Checks.U8_MAX, color => set("color", color));
   }
}
