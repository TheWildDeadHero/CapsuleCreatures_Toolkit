using Jade.Core.Battles;
using Jade.Core.Battles.Logic;
using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>What creatures can be or hold, and where items are sold.</summary>
internal sealed class PassivesItemsPanel : ContentPanel
{
   private readonly HolderPart passives;
   private readonly ItemPart items;
   private readonly ShopPart shops;
   private string tab = BattleKinds.PASSIVES;

   /// <summary>Makes the panel.</summary>
   public PassivesItemsPanel(BattlePage page) : base(page)
   {
      passives = new HolderPart(this, BattleKinds.PASSIVES);
      items = new ItemPart(this);
      shops = new ShopPart(this);
   }

   /// <inheritdoc/>
   public override string id => "passives_items";

   /// <inheritdoc/>
   public override string title => "Passives / Items";

   /// <inheritdoc/>
   public override string shown_title => page.project is null ? title
      : $"{word("passive", true)} / {word("item", true)}";

   /// <summary>Shows one of the lists: passives, items or shops.</summary>
   public void show_list(string list, string? name = null)
   {
      tab = list;
      (list == BattleKinds.PASSIVES ? passives.entries : list == BattleKinds.ITEMS ? items.holder.entries : null)
         ?.pick(name);
      refresh();
   }

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Tabs(
         [
            new Tab(BattleKinds.PASSIVES, word("passive", true)), new Tab(BattleKinds.ITEMS, word("item", true)),
            new Tab(SHOPS, "Shops"),
         ], tab, name => show_list(name),
         tab switch
         {
            BattleKinds.ITEMS => items.node(battle), SHOPS => shops.node(battle),
            _ => passives.entries.beside(battle, name => passives.form(battle, name)),
         });
   }

   private const string SHOPS = "shops";

   /// <summary>What names an entry; nothing while its logic can't be read.</summary>
   public static string users(BattleProject battle, string list, string name)
   {
      try
      {
         return Fields.listed(BattleReferences.follow(battle, list, name), "nothing");
      }
      catch (DocumentError)
      {
         return "nothing";
      }
   }
}
