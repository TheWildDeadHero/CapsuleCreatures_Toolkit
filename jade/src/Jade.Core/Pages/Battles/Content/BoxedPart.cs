using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Battles.TestSaves;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>The boxed creatures of a test save.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class BoxedPart(TestSavePanel panel)
{
   private readonly RowPart rows = new(panel, "boxes");
   private string? species;
   private long level = SavedCreature.NEW_LEVEL;
   private long steps;

   /// <summary>The boxes.</summary>
   public Node node(BattleProject battle, Document save)
   {
      List<string> names = Storage.names(battle);
      List<string> all = battle.names(BattleKinds.SPECIES);
      List<JsonObject> boxed = SaveBoxes.of(save);
      long size = Storage.sizes(battle).size;
      species = species is not null && all.Contains(species) ? species : all.FirstOrDefault();
      level = Math.Clamp(level, 1, SavedCreature.most_level(battle));
      return Fields.group(
         "Boxes",
         names.Count == 0 && boxed.Count == 0 ? new Label("The structure states no storage boxes.") : new Column(
            new Choice("Current box", names, SaveBoxes.current(save) is long now && now < names.Count ? (int)now : -1,
                       index => panel.change("Current box", one => SaveBoxes.set_current(one, panel.project, index))),
            rows.node(
               [new TableColumn("Slot"), new TableColumn("Box"), new TableColumn("Species"), new TableColumn("Level"),
                new TableColumn("Egg (steps left)")],
               boxed.Select(IReadOnlyList<TableCell> (one) => row(one, names, size)),
               new RowActions { more = picked => buttons(battle, boxed, all, picked) })));
   }

   private static TableCell[] row(JsonObject one, List<string> names, long size)
   {
      long slot = SavedCreature.slot_of(one);
      long box = slot >= 0 && size > 0 ? slot / size : 0;
      return
      [
         Fields.shown(one.get(SavedCreature.SLOT)), box < names.Count ? names[(int)box] : Fields.shown(box),
         Fields.shown(one.get(SavedCreature.SPECIES)), Fields.shown(one.get(SavedCreature.LEVEL)),
         Fields.shown(one.get(SavedCreature.HATCH)),
      ];
   }

   private IEnumerable<Node> buttons(BattleProject battle, List<JsonObject> boxed, List<string> all, int? picked)
   {
      long slot = picked is int index ? SavedCreature.slot_of(boxed[index]) : -1;
      bool has_eggs = Nurseries.eggs(battle) is not null;
      yield return Fields.choice("Species", all, species, name => species = name);
      yield return Fields.number("Level", level, 1, SavedCreature.most_level(battle), number => level = number);
      yield return new Button("Box", () => panel.change("Box creature",
                                                        save => SaveBoxes.put(save, panel.project, species!, level)))
      { enabled = species is not null, tip = "Put a creature into the current box (else the first free slot)" };
      yield return new Button("Unbox", () => panel.change("Unbox creature", save => SaveBoxes.remove(save, slot)))
      { enabled = picked is not null, tip = "Take the selected creature out" };

      if (!has_eggs)
      {
         yield break;
      }

      yield return Fields.number("Steps left", steps, 0, SavedCreature.most_steps(battle), number => steps = number);
      yield return new Button("Egg", () => egg(slot, steps))
      { enabled = picked is not null, tip = "Make the selected creature an egg with these steps left" };
      yield return new Button("Not egg", () => egg(slot, null))
      {
         enabled = picked is int at && boxed[at].ContainsKey(SavedCreature.HATCH),
         tip = "The selected egg is a creature again",
      };
   }

   private void egg(long slot, long? left)
   {
      panel.change("Boxed egg", save => SaveBoxes.set_egg(save, panel.project, slot, left));
   }
}
