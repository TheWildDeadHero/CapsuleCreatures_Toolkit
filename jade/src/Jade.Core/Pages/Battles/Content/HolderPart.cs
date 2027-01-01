using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Battles.Structure;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>Passives or items: whether they are announced, their point handlers and what names them.</summary>
internal sealed class HolderPart
{
   private readonly PassivesItemsPanel panel;
   private readonly string list;
   private readonly HandlersPart handlers;

   /// <summary>Makes the part for a list.</summary>
   public HolderPart(PassivesItemsPanel panel, string list)
   {
      this.panel = panel;
      this.list = list;
      handlers = new HandlersPart(panel, list);
      entries = new EntryPart(panel, BattleKinds.singular(list), battle => battle.names(list))
      {
         add = (battle, name) => BattleEntries.add(battle, list, name),
         copy = (battle, old, name) => BattleEntries.add(battle, list, name, old),
         rename = (battle, old, name) => BattleEntries.rename(battle, list, old, name),
         remove = (battle, name) => BattleEntries.remove(battle, list, name),
         move = (battle, name, by) => BattleEntries.move(battle, list, name, by),
      };
   }

   /// <summary>The entries.</summary>
   public EntryPart entries { get; }

   /// <summary>The fields of an entry.</summary>
   public Column form(BattleProject battle, string name)
   {
      return Fields.column(
         new Check("Announced (the battle shows it when its logic says announce;)",
                   PointHandlers.is_announced(battle, list, name),
                   is_on => panel.edit("Announce", () => PointHandlers.set_announced(battle, list, name, is_on))),
         handlers.node(battle, name),
         Fields.note($"Named by: {PassivesItemsPanel.users(battle, list, name)}"),
         new Button("Logic...", () => panel.page.open_logic($"{BattleKinds.singular(list)}:{name}"))
         {
            tip = "Show its .ceffect logic on Logic > Effects",
         });
   }
}
