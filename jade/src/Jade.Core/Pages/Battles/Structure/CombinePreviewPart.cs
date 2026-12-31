using Jade.Core.Battles;
using Jade.Core.Battles.Previews;
using Jade.Core.Battles.Structure;
using Jade.Core.Battles.TestSaves;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>Tries a combination method with some inputs.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class CombinePreviewPart(BattlePanel panel)
{
   private const string TYPED = "(type species and levels)";
   private const long MOST_LEVEL = 100;
   private const long MOST_HELD = 999;
   private const long USUAL_HELD = 99;

   private readonly Dictionary<int, string?> names = [];
   private readonly Dictionary<int, long> numbers = [];
   private string state = "";
   private string? save;

   /// <summary>The inputs and what the method makes of them.</summary>
   public Group node(BattleProject battle, string method, JsonObject one)
   {
      List<JsonObject> slots = CombineWords.slots(one);
      long count = Combination.count_of(one).max;
      OrderedDictionary<string, JsonObject>? boxed = boxed_of(battle);
      List<string> creatures = boxed?.Keys.ToList() ?? battle.battle.data.names(BattleKinds.SPECIES);
      int place = 0;
      List<JsonObject> records = [];
      List<Node?> inputs = [];

      for (int i = 0; i < count; i++)
      {
         bool is_item = i < slots.Count && CombineWords.is_item_slot(slots[i]);
         List<string> choices = is_item ? item_choices(battle, slots[i]) : creatures;
         // The boxed creatures fill the inputs in their order.
         string? usual = !is_item && boxed is not null ? choices.ElementAtOrDefault(place) : null;
         place += is_item ? 0 : 1;
         string? name = names.GetValueOrDefault(i) is string given && choices.Contains(given) ? given : usual;
         inputs.Add(input(i, choices, name, is_item, is_item || boxed is null));

         if (name is not null)
         {
            records.Add(is_item ? new JsonObject { ["item"] = name, ["held"] = number_of(i, true) }
                           : boxed?.GetValueOrDefault(name) ??
                             new JsonObject { ["species"] = name, ["level"] = number_of(i, false) });
         }
      }

      return Fields.group(
         "Preview (the engine's mirror, no random parts)", save_choice(battle), Fields.row(inputs),
         new TextField(null, state, text =>
         {
            state = text;
            panel.refresh();
         }) { placeholder = "Context values, flags and variables (NAME=VALUE, flag.NAME=1, var.NAME=5)" },
         new Label(text_of(battle, method, records)) { selectable = true });
   }

   private Choice save_choice(BattleProject battle)
   {
      return Fields.choice("Creatures", TestSaveFiles.all(battle).Select(path => Path.GetFileNameWithoutExtension(path))
                                                    .Prepend(TYPED), save ?? TYPED, name =>
      {
         save = name == TYPED ? null : name;
         names.Clear();
         panel.refresh();
      }) with { tip = "Typed inputs, or a test save's boxed creatures" };
   }

   // The boxed creatures of the picked test save by how they are shown; null for typed inputs.
   private OrderedDictionary<string, JsonObject>? boxed_of(BattleProject battle)
   {
      string? path = TestSaveFiles.all(battle).Find(one => Path.GetFileNameWithoutExtension(one) == save);

      if (path is null)
      {
         save = null;
         return null;
      }

      OrderedDictionary<string, JsonObject> made = [];

      try
      {
         foreach (JsonObject one in SaveBoxes.of(TestSaveFiles.open(path)))
         {
            made[$"slot {Fields.shown(one.get(SavedCreature.SLOT))}: {Fields.shown(one.get(SavedCreature.SPECIES))} " +
                 $"Lv {Fields.shown(one.get(SavedCreature.LEVEL, 1L))}"] = one;
         }
      }
      catch (Exception error) when (error is DocumentError or IOException or System.Text.Json.JsonException)
      {
         made.Clear();
      }

      return made;
   }

   private static List<string> item_choices(BattleProject battle, JsonObject slot)
   {
      List<string> given = CombineWords.items(slot);
      return given is ["any"] ? battle.battle.data.names(BattleKinds.ITEMS) : given;
   }

   private long number_of(int input, bool is_item)
   {
      return numbers.TryGetValue(input, out long number) ? is_item ? number : Math.Clamp(number, 1, MOST_LEVEL)
         : is_item ? USUAL_HELD : 1;
   }

   private Row input(int index, List<string> choices, string? name, bool is_item, bool has_number)
   {
      return new Row(
         Fields.optional_choice($"Input {index + 1}", choices, name, chosen =>
         {
            names[index] = chosen;
            panel.refresh();
         }),
         !has_number ? null : Fields.number(is_item ? "Held" : "Level", number_of(index, is_item), is_item ? 0 : 1,
                       is_item ? MOST_HELD : MOST_LEVEL, value =>
                       {
                          numbers[index] = value;
                          panel.refresh();
                       }) with { tip = is_item ? "How many the bag holds" : "Level" }) { key = $"input {index}" };
   }

   private string text_of(BattleProject battle, string method, List<JsonObject> records)
   {
      if (records.Count == 0)
      {
         return "(choose the inputs)";
      }

      try
      {
         (JsonObject context, Dictionary<string, long> game) = CombineTexts.read_state(state);
         return CombineTexts.text_of(CombineTexts.preview(battle, method, records, context, game), records);
      }
      catch (DocumentError problem)
      {
         return $"(no preview: {problem.Message})";
      }
   }
}
