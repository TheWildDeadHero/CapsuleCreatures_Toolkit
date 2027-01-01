using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>The shops and what they sell.</summary>
internal sealed class ShopPart
{
   private readonly PassivesItemsPanel panel;
   private readonly EntryPart shops;

   /// <summary>Makes the part.</summary>
   public ShopPart(PassivesItemsPanel panel)
   {
      this.panel = panel;
      shops = new EntryPart(panel, "shop", Inventory.shops)
      {
         add = Inventory.add_shop, rename = Inventory.rename_shop, remove = Inventory.remove_shop,
      };
   }

   /// <summary>The shops beside the picked one's items.</summary>
   public Node node(BattleProject battle)
   {
      return shops.beside(battle, shop => new NamesPart(panel, "item")
      {
         line = item => $"{item}  {price_of(battle, item)}", is_ordered = false,
      }.node("Sells (at the items' prices)", Inventory.shop_items(battle, shop), battle.names(BattleKinds.ITEMS),
             wanted => change(battle, shop, wanted)));
   }

   private void change(BattleProject battle, string shop, List<string> wanted)
   {
      List<string> had = Inventory.shop_items(battle, shop);
      panel.edit("Shop item", () =>
      {
         foreach (string item in had.Except(wanted))
         {
            Inventory.remove_shop_item(battle, shop, item);
         }

         foreach (string item in wanted.Except(had))
         {
            Inventory.add_shop_item(battle, shop, item);
         }
      });
   }

   private static string price_of(BattleProject battle, string item)
   {
      try
      {
         return Fields.shown(Inventory.fields_of(battle, item).price);
      }
      catch (DocumentError)
      {
         return "?";
      }
   }
}
