using System.Text.Json;
using Jade.Core.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>Data without a page of its own, as JSON.</summary>
internal sealed class DataPanel : BattlePanel
{
   private const int TEXT_LINES = 24;
   private static readonly string[] objects = ["rules", "stats", "growth", "monster_layout"];

   private readonly EntryPart traits;
   private string kind = BattleKinds.TRAITS;
   private (string what, string text, string problem)? wrong;

   /// <summary>Makes the panel.</summary>
   public DataPanel(BattlePage page) : base(page)
   {
      traits = new EntryPart(this, "trait", battle => battle.names(BattleKinds.TRAITS))
      {
         add = (battle, name) => BattleEntries.add(battle, BattleKinds.TRAITS, name),
         remove = (battle, name) => BattleEntries.remove(battle, BattleKinds.TRAITS, name),
      };
   }

   /// <inheritdoc/>
   public override string id => "data";

   /// <inheritdoc/>
   public override string title => "Other data";

   /// <inheritdoc/>
   protected override Document document => project.part_of(kind);

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      Row head = Fields.row(
         Fields.choice("Section", [BattleKinds.TRAITS, .. objects], kind, wanted =>
         {
            kind = wanted;
            wrong = null;
            refresh();
         }), new Label($"In {Path.GetFileName(document.path)}", TextStyle.Muted));
      return new Column(head, kind == BattleKinds.TRAITS
                           ? traits.beside(battle, name => text(name, BattleEntries.entry(battle, kind, name),
                                                                value => set_trait(name, value)))
                           : new Scroll(text(kind, battle.data_of(kind).get(kind), set_object)) { weight = 1 });
   }

   private Node text(string what, object? value, Action<object?> set)
   {
      wrong = wrong?.what == what ? wrong : null;
      return new TextField(null, wrong?.text ?? JsonText.format(value), given =>
      {
         try
         {
            object? parsed = JsonText.parse(given);
            wrong = null;
            set(parsed);
         }
         catch (JsonException error)
         {
            wrong = (what, given, $"JSON error: {error.Message}");
         }

         refresh();
      }) { mono = true, lines = TEXT_LINES, problem = wrong?.problem, key = "json" };
   }

   private void set_object(object? value) => edit($"Edit {kind}", () => project.data_of(kind)[kind] = value);

   private void set_trait(string old, object? value)
   {
      if (value is not JsonObject entry || entry.text(Given.NAME) is not string name || name.Trim().Length == 0)
      {
         report("An entry is an object with a \"name\".");
         return;
      }

      edit("Edit trait", () =>
      {
         name = name.Trim();

         if (name != old)
         {
            BattleEntries.rename(project, kind, old, name);
         }

         JsonObject live = BattleEntries.entry(project, kind, name);
         live.Clear();
         live[Given.NAME] = name;

         foreach ((string key, object? given) in entry.Where(one => one.Key != Given.NAME))
         {
            BattleEntries.set(project, kind, name, key, given);
         }
      });
      traits.pick(name);
   }
}
