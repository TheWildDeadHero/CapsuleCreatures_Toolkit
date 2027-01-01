using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Battles.TestSaves;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>The creatures a test save has left at the nurseries, and what waits there.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class KeptPart(TestSavePanel panel)
{
   private const string EMPTY = "(empty)";
   private const long MOST_LEVEL = 255;

   private readonly RowPart rows = new(panel, "nursery");
   private string? home;
   private string? species;
   private long level = SavedCreature.NEW_LEVEL;
   private long gained;

   /// <summary>The picked nursery.</summary>
   public Node node(BattleProject battle, Document save)
   {
      const string TITLE = "Nursery (Structure > Nursery)";
      List<string> names = Nurseries.names(battle);
      List<string> all = battle.names(BattleKinds.SPECIES);
      home = home is not null && names.Contains(home) ? home : names.FirstOrDefault();
      species = species is not null && all.Contains(species) ? species : all.FirstOrDefault();

      if (home is null)
      {
         return Fields.group(TITLE, new Label("The structure states no nursery."));
      }

      Dictionary<long, JsonObject> held = SaveNursery.held(save, battle, home).DistinctBy(SavedCreature.slot_of)
                                                     .ToDictionary(SavedCreature.slot_of);
      int slots = (int)SaveNursery.slots(battle, home);
      return Fields.group(
         TITLE,
         names.Count > 1 ? Fields.choice("Nursery", names, home, name =>
         {
            home = name;
            panel.refresh();
         }) : null,
         rows.node(
            [new TableColumn("Slot"), new TableColumn("Species"), new TableColumn("Level when left"),
             new TableColumn("Experience gained")],
            Enumerable.Range(0, slots).Select(IReadOnlyList<TableCell> (slot) =>
               held.GetValueOrDefault(slot) is JsonObject one
                  ? [Fields.shown((long)slot), Fields.shown(one.get(SavedCreature.SPECIES)),
                     Fields.shown(one.get(SavedCreature.LEVEL)), Fields.shown(one.integer(SaveNursery.GAINED, 0))]
                  : [Fields.shown((long)slot), EMPTY, "", ""]),
            new RowActions { more = picked => buttons(all, held, picked) }),
         result(battle, save, all));
   }

   private IEnumerable<Node> buttons(List<string> all, Dictionary<long, JsonObject> held, int? picked)
   {
      yield return Fields.choice("Species", all, species, name => species = name);
      yield return Fields.number("Level", level, 1, MOST_LEVEL, number => level = number);
      yield return Fields.number("Gained", gained, 0, int.MaxValue, number => gained = number);
      yield return new Button("Leave", () => panel.change("Nursery slot", save => SaveNursery.put(
         save, panel.project, home, picked!.Value, (species!, level, gained))))
      { enabled = picked is not null && species is not null, tip = "Leave a record in the selected slot" };
      yield return new Button("Take back", () => panel.change("Nursery slot", save => SaveNursery.take(
         save, panel.project, home, picked!.Value)))
      { enabled = picked is int slot && held.ContainsKey(slot), tip = "Empty the selected slot" };
   }

   private Row result(BattleProject battle, Document save, List<string> all)
   {
      JsonObject? waiting = SaveNursery.result(save, battle, home);
      string? name = waiting?.text(SavedCreature.SPECIES);
      long? hatch = waiting?.get(SavedCreature.HATCH) as long?;
      bool has_eggs = Nurseries.eggs(battle) is not null;
      return Fields.row(
         Fields.optional_choice("Waiting result", all, name, picked => set(picked, hatch)),
         new Check("Egg, steps left", hatch is not null, is_on => set(name, is_on ? 0 : null))
         { enabled = has_eggs && name is not null },
         Fields.number(null, hatch ?? 0, 0, SavedCreature.most_steps(battle), steps => set(name, steps))
         with { enabled = hatch is not null, key = "hatch" });

      void set(string? picked, long? steps)
      {
         panel.change("Nursery result", one => SaveNursery.set_result(one, panel.project, home, picked, steps));
      }
   }
}
