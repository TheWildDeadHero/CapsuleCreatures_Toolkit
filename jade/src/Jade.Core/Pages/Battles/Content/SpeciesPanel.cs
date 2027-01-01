using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Battles.Previews;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>The species: types, stats, moves and how they grow.</summary>
internal sealed class SpeciesPanel : EntryPanel
{
   private const string BASE = "base";
   private const string TYPES = "types";
   private const string PASSIVES = "passives";
   private const string LEARNSET = "learnset";
   private const string PERCENT_TIP = "the chance an unowned creature holds the item: a percentage or a fraction";
   private const double NAMES_WIDTH = 260;

   private readonly RowPart learnset;
   private readonly RowPart unowned;
   private readonly NamesPart teachable;
   private readonly NamesPart combine_moves;
   private readonly TransformsPart transforms;
   private readonly FormsPart forms;
   private readonly Dictionary<string, long> inputs = [];
   private string tab = "details";
   private long? preview_level;
   private long defeated_level = 1;

   /// <summary>Makes the panel.</summary>
   public SpeciesPanel(BattlePage page) : base(page, BattleKinds.SPECIES)
   {
      learnset = new RowPart(this, LEARNSET);
      unowned = new RowPart(this, "unowned items");
      teachable = new NamesPart(this, "teachable move") { is_ordered = false };
      combine_moves = new NamesPart(this, "combine move");
      transforms = new TransformsPart(this);
      forms = new FormsPart(this);
   }

   /// <inheritdoc/>
   public override string id => "species";

   /// <inheritdoc/>
   public override string title => "Species";

   /// <inheritdoc/>
   protected override Node form(BattleProject battle, string name, JsonObject entry)
   {
      return new Tabs(
         [
            new Tab("details", "Details"), new Tab("moves", word("move", true)), new Tab("items", "Held items"),
            new Tab("transforms", "Transformations"), new Tab("forms", "Forms"), new Tab("yields", "Yields"),
         ], tab, chosen =>
         {
            tab = chosen;
            refresh();
         }, tab switch
         {
            "moves" => moves(battle, name, entry),
            "items" => held(battle, name),
            "transforms" => transforms.node(battle, name),
            "forms" => forms.node(battle, name),
            "yields" => yields(battle, name),
            _ => details(battle, name, entry),
         });
   }

   private Column details(BattleProject battle, string name, JsonObject entry)
   {
      return Fields.column(
         types(battle, entry), bases(battle, name, entry), passives(battle, entry), fields(battle, name),
         Fields.row(
            Fields.choice(word("growth"), battle.growth_names, entry.text("growth"), growth => set("growth", growth)),
            Fields.number($"{word("exp")} yield", entry.get("exp_yield", 0L), 0, Checks.U16_MAX,
                          amount => set("exp_yield", amount))),
         Fields.row(Fields.text("Front sprite", entry.get("front"), sprite => set("front", sprite?.Trim())),
                    Fields.text("Back sprite", entry.get("back"), sprite => set("back", sprite?.Trim()))));
   }

   private Row types(BattleProject battle, JsonObject entry)
   {
      List<string> names = battle.names(BattleKinds.TYPES);
      List<string> own = entry.texts(TYPES);
      long most = Math.Clamp(Math.Max(Chart.options(battle).types_per_species, own.Count), 1, Chart.MAX_TYPES);
      return Fields.row(Enumerable.Range(0, (int)most).Select(i => i == 0
         ? Fields.choice(word("type"), names, own.FirstOrDefault(), type => put(i, type))
         : Fields.optional_choice($"{word("type")} {i + 1}", names, own.ElementAtOrDefault(i), type => put(i, type))));

      void put(int at, string? type)
      {
         List<string?> all = [.. own, .. Enumerable.Repeat<string?>(null, Math.Max(0, at + 1 - own.Count))];
         all[at] = type;
         set(TYPES, new JsonArray(all.OfType<string>()), "Set types");
      }
   }

   private Group bases(BattleProject battle, string name, JsonObject entry)
   {
      List<StatRow> stats = Stats.rows(battle);
      List<object?> values = [.. entry.array(BASE) ?? [], .. Enumerable.Repeat<object?>(1L, stats.Count)];
      values = values.Take(stats.Count).ToList();
      return Fields.group($"Base {word("stat", true)}",
         Fields.row(stats.Select((stat, i) => Fields.number(label_of(stat), values[i], 1, Checks.U16_MAX, value =>
         {
            JsonArray all = new(values) { [i] = value };
            set(BASE, all, "Set base stats");
         }))),
         preview(battle, name, stats));
   }

   private Row preview(BattleProject battle, string name, List<StatRow> stats)
   {
      long most = LevelRules.most(battle);
      long level = Math.Min(preview_level ?? most, most);
      OrderedDictionary<string, long> offered = Record.stat_inputs(battle);
      return Fields.row([
         Fields.number($"{word("stat", true)} at {word("level")}", level, 1, most, value =>
         {
            preview_level = value;
            refresh();
         }),
         .. offered.Select(one => Fields.number(one.Key, Math.Min(inputs.GetValueOrDefault(one.Key), one.Value), 0,
                                                one.Value, value =>
         {
            inputs[one.Key] = value;
            refresh();
         })),
         new Label(preview_text(battle, name, stats, level, offered)) { key = "preview" }]);
   }

   private string preview_text(BattleProject battle, string name, List<StatRow> stats, long level,
                               OrderedDictionary<string, long> offered)
   {
      try
      {
         List<long> values = GrowthValues.stats_of(battle.compiled_or_throw(), name, level, given("gene"),
                                                   given("training"), null, given("awaken"));
         return string.Join("  ", stats.Zip(values, (stat, value) => $"{label_of(stat)} {value}"));
      }
      catch (DocumentError error)
      {
         return $"({error.Message})";
      }

      List<long>? given(string input)
      {
         return offered.TryGetValue(input, out long most)
            ? Enumerable.Repeat(Math.Min(inputs.GetValueOrDefault(input), most), stats.Count).ToList() : null;
      }
   }

   private Row passives(BattleProject battle, JsonObject entry)
   {
      List<string> slots = PassiveSlots.names(battle);
      List<object?> own = [.. (entry.array(PASSIVES) ?? []).Take(slots.Count)];
      own.AddRange(Enumerable.Repeat<object?>(null, slots.Count - own.Count));
      return Fields.row(slots.Select((slot, i) => Fields.optional_choice(
         slots.Count == 1 ? word("passive") : $"{word("passive")}: {slot}", battle.names(BattleKinds.PASSIVES),
         own[i] as string, passive =>
         {
            JsonArray all = new(own) { [i] = passive };

            while (all.Count > 0 && all[^1] is null)
            {
               all.RemoveAt(all.Count - 1);
            }

            set(PASSIVES, all, $"Set {word("passive", true)}");
         }) with { tip = $"the passive of the slot {JsonText.repr(slot)} (Structure > Passive slots)" }));
   }

   private Group fields(BattleProject battle, string name)
   {
      List<FieldValue> values = SpeciesFields.values_of(battle, name);
      return Fields.group("Species fields",
         values.Count == 0 ? Fields.note("none (Structure > Species fields)")
            : Fields.row(values.Select(one => field(name, one))),
         Fields.note(eggs(battle, values)));
   }

   private Node field(string name, FieldValue one)
   {
      string tip = $"species.{one.field.name}: 0-{one.field.max}" +
                   (one.is_own ? "" : $" (the field's default {Fields.shown(one.field.usual)})");

      if (one.field.values.Count == 0)
      {
         return Fields.number(one.field.name, one.value, 0, one.field.max, value => put(value)) with { tip = tip };
      }

      string? now = one.value is long at && at >= 0 && at < one.field.values.Count ? one.field.values[(int)at]
         : one.value as string;
      return Fields.choice(one.field.name, one.field.values, now, put) with { tip = tip };

      void put(object value)
      {
         edit("Set species field", () => SpeciesFields.set_value(project, name, one.field.name, value));
      }
   }

   private static string eggs(BattleProject battle, List<FieldValue> values)
   {
      if (Nurseries.egg_row(battle) is not OrderedDictionary<string, string> egg)
      {
         return "no eggs (Structure > Nursery)";
      }

      long cycles = values.FirstOrDefault(one => one.field.name == egg["cycles_field"])?.value as long? ?? 0;
      List<(string name, long steps)> methods = Nurseries.egg_methods(battle);
      string steps = methods.Count == 0 ? "no method delivers eggs"
         : string.Join(", ", methods.Select(one => $"{one.name}: {one.steps * cycles} steps"));
      string look = egg["sprite_field"].Length > 0 ? ""
         : $"; every egg shows {(egg["sprite"].Length > 0 ? egg["sprite"] : "the game's own egg drawing")}";
      return $"an egg hatches after {steps}{look}";
   }

   private Column moves(BattleProject battle, string name, JsonObject entry)
   {
      List<(long level, string move)> rows = Learnsets.of(entry);
      List<string> all = battle.names(BattleKinds.MOVES);
      long most = LevelRules.most(battle);
      return Fields.column(
         new Label("Learnset"),
         learnset.node(
            [
               new TableColumn(word("level"), CellKind.Text),
               new TableColumn(word("move"), CellKind.Choice) { options = all },
            ],
            rows.Select(IReadOnlyList<TableCell> (one) => [Fields.shown(one.level), one.move]),
            new RowActions
            {
               commit = (row, column, text) => change_learned(battle, rows, row, column, text),
               add_text = "Add...",
               add = () => ask_one("Learn move", $"{word("move")}:", all, move => edit(
                  "Learn move", () => Learnsets.learn(project, name, Math.Clamp(rows.LastOrDefault().level, 1, most),
                                                      move))),
               remove = row => set(LEARNSET, learned(rows.Where((_, i) => i != row)), "Remove learnset rows"),
            }),
         Fields.row(
            new Column(teachable.node("Teachable", Learnsets.teachable(battle, name) ?? [], all,
                                      wanted => change_teachable(name, wanted)),
                       Learnsets.teachable(battle, name) is { Count: > 0 } ? null
                          : Fields.note("(none listed: any move while no species lists any)")) { width = NAMES_WIDTH },
            new Column(combine_moves.node("Combine moves", entry.texts("combine_moves"), all, wanted => set(
                          "combine_moves", wanted.Count > 0 ? new JsonArray(wanted) : null, "Set combine moves")),
                       Fields.note("Moves a combination may teach a result of this species (Structure > Combination: " +
                                   "a method's combine_moves source).")) { width = NAMES_WIDTH }));
   }

   private void change_teachable(string name, List<string> wanted)
   {
      List<string> had = Learnsets.teachable(project, name) ?? [];
      edit("Teachable", () =>
      {
         foreach (string move in had.Except(wanted).Concat(wanted.Except(had)).ToList())
         {
            Learnsets.set_teachable(project, name, move, wanted.Contains(move));
         }
      });
   }

   private void change_learned(BattleProject battle, List<(long level, string move)> rows, int row, int column,
                               string text)
   {
      long? level = column == 0 ? Fields.typed(text) : rows[row].level;

      if (level is not long at || at < 1 || at > LevelRules.most(battle))
      {
         report($"a level is 1 to {LevelRules.most(battle)}");
         return;
      }

      rows[row] = (at, column == 0 ? rows[row].move : text);
      set(LEARNSET, learned(rows.OrderBy(one => one.level)), "Learn move");
   }

   private static JsonArray learned(IEnumerable<(long level, string move)> rows)
   {
      return new JsonArray(rows.Select(one => new JsonArray([one.level, one.move])));
   }

   private Column held(BattleProject battle, string name)
   {
      List<JsonObject> rows = UnownedItemEdits.of(battle, name);
      string draw = UnownedItemEdits.draw_text(battle);
      return Fields.column(
         new Label("Held items (unowned)"),
         unowned.node(
            [
               new TableColumn(word("item"), CellKind.Choice) { options = battle.names(BattleKinds.ITEMS) },
               new TableColumn("Chance", CellKind.Text) { tip = PERCENT_TIP },
            ],
            rows.Select(IReadOnlyList<TableCell> (one) =>
            [
               Fields.shown(one.get(UnownedItemEdits.ITEM)),
               UnownedItemEdits.chance_text(one.get(UnownedItemEdits.CHANCE)),
            ]),
            new RowActions
            {
               commit = (row, column, text) => change_held(name, rows[row], column, text.Trim()),
               add_text = "Add...",
               add = () => ask_one("Unowned held item", $"{word("item")}:", battle.names(BattleKinds.ITEMS),
                                   item => edit(
                  "Unowned held item", () => UnownedItemEdits.set(project, name, item, "5%"))),
               remove = row => edit("Remove unowned held item",
                                    () => UnownedItemEdits.remove(project, name, item_of(rows[row]))),
               move = (row, by) => edit("Move unowned held item",
                                        () => UnownedItemEdits.move(project, name, item_of(rows[row]), by)),
            }),
         Fields.note(rows.Count == 0 ? "(none: an unowned creature holds nothing)"
                        : UnownedItemEdits.describe(battle, name)),
         Fields.note(draw.Length > 0 ? $"{draw} at the start of a battle"
                        : "no species lists items: a battle draws nothing"));

      static string item_of(JsonObject one) => Fields.shown(one.get(UnownedItemEdits.ITEM));
   }

   private void change_held(string name, JsonObject row, int column, string text)
   {
      string item = Fields.shown(row.get(UnownedItemEdits.ITEM));
      object chance = row.get(UnownedItemEdits.CHANCE) ?? 0L;
      edit("Unowned held item", () =>
      {
         if (column == 0)
         {
            UnownedItemEdits.set(project, name, text, chance);
            UnownedItemEdits.remove(project, name, item);
         }
         else
         {
            UnownedItemEdits.set(project, name, item, text);
         }
      });
   }

   private Column yields(BattleProject battle, string name)
   {
      List<YieldRow> rows = GrowthEdits.yields(battle, name);
      defeated_level = Math.Min(defeated_level, LevelRules.most(battle));
      return Fields.column(
         Fields.note("What defeating this species gives each stat of everyone sharing its experience (Structure > " +
                     "Growth & training: the gain formula, the caps, the yield fields)."),
         rows.Count == 0 ? new Label("no yields (Structure > Growth & training)")
            : Fields.row(rows.Select(one => Fields.number(one.stat, one.value, 0, one.max, value => edit(
               "Set yield", () => GrowthEdits.set_yield(project, name, one.stat, value))) with
            {
               tip = $"species field {one.field}{(one.is_own ? "" : " (the field's default)")}",
            })),
         Fields.row(Fields.number("Defeated by a creature of level", defeated_level, 1, LevelRules.most(battle),
                                  value =>
         {
            defeated_level = value;
            refresh();
         }), new Label(trained(battle, name))));
   }

   private string trained(BattleProject battle, string name)
   {
      try
      {
         List<string> gains = Stats.rows(battle).Zip(GrowthEdits.trained(battle, name, defeated_level))
            .Where(one => one.Second != 0).Select(one => $"{one.First.name} +{one.Second}").ToList();
         return gains.Count > 0 ? string.Join(", ", gains) : "nothing";
      }
      catch (DocumentError error)
      {
         return $"({error.Message})";
      }
   }

   private static string label_of(StatRow stat) => Given.is_filled(stat.shorter) ? stat.shorter : stat.label;
}
