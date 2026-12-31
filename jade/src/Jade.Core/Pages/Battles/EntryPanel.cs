using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles;

/// <summary>A panel on one of the battle's lists: the entries, and the picked one's fields.</summary>
internal abstract class EntryPanel : ContentPanel
{
   private readonly string kind;

   /// <summary>Makes a panel for a list.</summary>
   /// <param name="page">The page it is on.</param>
   /// <param name="kind">The list.</param>
   protected EntryPanel(BattlePage page, string kind) : base(page)
   {
      this.kind = kind;
      bool is_key = kind == BattleKinds.SPECIES;
      entries = new EntryPart(this, BattleKinds.singular(kind), battle => battle.names(kind))
      {
         add = (battle, name) => BattleEntries.add(battle, kind, name),
         copy = (battle, old, name) => BattleEntries.add(battle, kind, name, old),
         rename = (battle, old, name) => BattleEntries.rename(battle, kind, old, name),
         rename_question = is_key
            ? "Renaming a species changes its key (species:NAME), so saved creatures of the old name no longer match " +
              "it. Rename anyway?" : null,
         remove = (battle, name) => BattleEntries.remove(battle, kind, name),
         move = (battle, name, by) => BattleEntries.move(battle, kind, name, by),
      };
   }

   /// <summary>The entries.</summary>
   public EntryPart entries { get; }

   /// <inheritdoc/>
   public override string shown_title => page.project is null ? title : Terms.kind_word(project, kind, true);

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return entries.beside(battle, name => form(battle, name, BattleEntries.entry(battle, kind, name)));
   }

   /// <summary>The fields of an entry.</summary>
   protected abstract Node form(BattleProject battle, string name, JsonObject entry);

   /// <summary>Gives the picked entry's key a value; null takes it away.</summary>
   protected void set(string key, object? value, string? label = null)
   {
      if (entries.selected(project) is string name &&
          !JsonValues.same(BattleEntries.entry(project, kind, name).get(key), value))
      {
         edit(label ?? $"Set {key}", () => BattleEntries.set(project, kind, name, key, value));
      }
   }
}
