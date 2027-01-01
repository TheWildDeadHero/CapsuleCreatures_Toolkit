using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Compilers.Battles;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>How a creature without an owner gets the item it holds.</summary>
internal sealed class UnownedRollPanel(BattlePage page) : BattlePanel(page)
{
   private const string NOTE =
      "When a battle starts, every battler of an unowned party that holds no item draws once against its species' " +
      "unowned held items (Content > Species: Unowned items): the draw falls into an item's share, in the list's " +
      "order, " +
      "or into the share of no item. The draw's outcomes are by default the least common multiple of the chances; " +
      "give a size when the game rolls a fixed number (100, 256) that every chance divides.";

   private const long START = 100;

   /// <inheritdoc/>
   public override string id => "unowned_roll";

   /// <inheritdoc/>
   public override string title => "Unowned held items";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      const string SIZE = "Unowned item draw size";
      (long? out_of, string empty) = UnownedItemEdits.roll(battle);
      long shown = out_of ?? UnownedItemEdits.table(battle)?.out_of ?? START;
      return new Scroll(Fields.column([
         Fields.note(NOTE),
         Fields.row(
            Fields.optional("Draw size (out_of)", out_of, 1, ushort.MaxValue,
                            size => edit(SIZE, () => UnownedItemEdits.set_roll(project, size, empty)),
                            Fields.shown(shown)),
            new Check("Default (the chances' least common multiple)", out_of is null,
                      is_usual => edit(SIZE, () => UnownedItemEdits.set_roll(project, is_usual ? null : shown,
                                                                             empty)))),
         Fields.choice("No item's share", UnownedItems.EMPTY_PLACES, empty,
                       place => edit("Unowned item draw empty share",
                                     () => UnownedItemEdits.set_roll(project, out_of, place))),
         new Label("The draw:"),
         .. UnownedItemEdits.draw_lines(battle).Select(line =>
                                                       new Label(line, TextStyle.Mono) { selectable = true })]));
   }
}
