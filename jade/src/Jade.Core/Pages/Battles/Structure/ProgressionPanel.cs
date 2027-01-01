using System.Globalization;
using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>What a new creature starts with and how it grows.</summary>
internal sealed class ProgressionPanel : BattlePanel
{
   private const string USUAL_ORDER = "(engine default)";
   private const string DEFAULT_TIP = "engine default (the manifest leaves it out)";
   private const int MAX_ELEMENT = 255;

   private static readonly Dictionary<string, string> titles = new()
   {
      ["learn.on_full"] = "No free move slot", ["learn.default_moves"] = "Starting moves",
      ["exp_policy.share"] = "Shared by", ["exp_policy.receivers"] = "Received by",
      ["exp_policy.outsider"] = "Outsider bonus",
   };

   private readonly RowPart entries;
   private readonly Dictionary<string, long> inputs = [];
   private string? species;
   private int element;

   /// <summary>Makes the panel.</summary>
   public ProgressionPanel(BattlePage page) : base(page) => entries = new RowPart(this, "generation");

   /// <inheritdoc/>
   public override string id => "progression";

   /// <inheritdoc/>
   public override string title => "Progression";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<string> targets = battle.targets();
      List<GenerationRow> rows = Generation.rows(battle);
      GenerationRow? now = entries.picked(rows.Count) is int at ? rows[at] : null;
      return new Scroll(Fields.column(
         policy(battle, Generation.LEARN, "Learning moves"), policy(battle, Generation.EXPERIENCE, "Experience"),
         Fields.group("Record (also on the Record page)", Fields.row(
            Fields.number($"Creatures per {word("party")}", Record.party_size(battle), 1,
                          Record.max_party_size(targets),
                          value => edit("Party size", () => Record.set_party_size(project, value, targets))),
            Fields.number("Move slots", Record.move_slots(battle), 1, LayoutCompiler.MAX_MOVE_SLOTS,
                          value => edit("Move slots", () => Record.set_move_slots(project, value))))),
         new Label("Generation of a new record, in random-draw order:"),
         Fields.note(Generation.is_default(battle) ? "engine default (the manifest has no generation list)"
                        : $"{rows.Count}/{GenerationCompiler.MAX_ENTRIES} entries"),
         table(battle, rows), now is null ? null : form(battle, now)));
   }

   private Group policy(BattleProject battle, string part, string heading)
   {
      return Fields.group(heading,
         Fields.row(Generation.CHOICES.Where(one => one.Key.StartsWith(part + ".",
                                                                       StringComparison.Ordinal)).Select(one =>
         {
            (string? value, bool is_default) = Generation.choice(battle, one.Key);
            return Fields.choice(titles.GetValueOrDefault(one.Key, one.Key), one.Value, value,
                                 word => edit("Progression", () => Generation.set_choice(project, one.Key, word))) with
            { tip = is_default ? DEFAULT_TIP : null };
         })),
         Generation.problem_of(battle, part) is string problem ? new Label(problem, TextStyle.Error) : null);
   }

   private Node table(BattleProject battle, List<GenerationRow> rows)
   {
      TextStyle style = Generation.is_default(battle) ? TextStyle.Muted : TextStyle.Normal;
      int? now = entries.picked(rows.Count);
      return entries.node(
         [
            new TableColumn("#"), new TableColumn("Role"), new TableColumn("Fills it with"),
            new TableColumn("Random draws"),
            new TableColumn("Kind"), new TableColumn("Problem"),
         ],
         rows.Select(IReadOnlyList<TableCell> (row) => new[]
         {
            Fields.shown((long)row.index), row.role ?? "?", way_text(row), draws_text(row), row.kind ?? "",
         }.Select(text => new TableCell(text) { style = style }).Append(
            new TableCell(row.problem ?? "") { style = TextStyle.Error }).ToList()),
         new RowActions
         {
            add_text = "Add...",
            add = () => ask_one("Add generation entry", "Role:", Generation.role_choices(battle),
                                role => edit("Add generation entry",
                                             () => Generation.add(project, role, Generation.RANDOM, now + 1))),
            remove = row => edit("Remove generation entry", () => Generation.remove(project, row)),
            move = (row, by) => edit("Move generation entry", () => Generation.move_to(project, row, row + by)),
            more = _ => [new Button("Engine default", () => edit("Engine generation", () => Generation.reset(project)))
            {
               tip = "The engine's generation list",
            }],
         });
   }

   private static string way_text(GenerationRow row)
   {
      return row.way switch
      {
         Generation.RANDOM => $"random [{Fields.shown(row.low)}, {Fields.shown(row.high)}]" +
                              (row.order is null ? "" : " " + row.order),
         Generation.CONSTANT => $"constant {Fields.shown(row.value)}",
         Generation.DERIVED => $"derived {row.expression}" + (row.range is null ? ""
                                                              : $" in {JsonText.repr(row.range)}"),
         _ => "?",
      };
   }

   private static string draws_text(GenerationRow row)
   {
      if (row.draws == 0)
      {
         return "no draw";
      }

      string text = row.draws == 1 ? $"draw {row.first}" : $"draws {row.first}-{row.first + row.draws - 1}";
      return text + (row.is_species ? " (when the species has two passives)" : "");
   }

   private Group form(BattleProject battle, GenerationRow row)
   {
      int at = row.index;
      return Fields.group("Selected entry",
         Fields.row(
            Fields.choice("Role", Generation.role_choices(battle), row.role,
                          role => edit("Generation role", () => Generation.set_role(project, at, role))),
            Fields.choice("Fills it with", Generation.WAYS, row.way,
                          way => edit("Generation way", () => Generation.set_way(project, at, way)))),
         row.way switch
         {
            Generation.RANDOM => random(row, at),
            Generation.CONSTANT => Fields.number(
               "Constant", row.value, 0, uint.MaxValue,
               value => edit("Generation constant", () => Generation.set_constant(project, at, value))),
            Generation.DERIVED => derived(battle, row, at),
            _ => null,
         });
   }

   private Row random(GenerationRow row, int at)
   {
      (string low, string high) = (Fields.shown(row.low), Fields.shown(row.high));
      return Fields.row(
         new TextField("Random range", low, text => set(text.Trim(), high)),
         new TextField("to", high, text => set(low, text.Trim())),
         Fields.optional_choice("Draw order", GenerationCompiler.WIDE_ORDERS.Keys, row.order,
                                order => edit("Generation draw order", () => Generation.set_order(project, at, order)),
                                USUAL_ORDER) with
         {
            enabled = row.is_wide,
            tip = $"Which half of a wide range is drawn first (default {GenerationCompiler.WIDE_ORDERS.GetAt(0).Key})",
         });

      void set(string from, string to) => edit("Generation range", () => Generation.set_random(project, at, from, to));
   }

   private Column derived(BattleProject battle, GenerationRow row, int at)
   {
      ExpressionNames names = Generation.derived_names(battle);
      return Fields.column(
         Fields.expression("Derived", row.expression, text => set(text, row.range), names.words, row.problem),
         new TextField("Derived range", row.range is null ? "" : string.Join(" ", row.range), text =>
         {
            List<long?> parts = text.Split(' ', StringSplitOptions.RemoveEmptyEntries).Select(Fields.typed).ToList();

            if (parts.Count is not (0 or 2) || parts.Contains(null))
            {
               report("The range is two whole numbers (or empty: the role's values).");
               return;
            }

            set(row.expression ?? "", parts.Count == 0 ? null : new JsonArray { parts[0], parts[1] });
         }) { placeholder = "the role's values" },
         Fields.note($"Reads: {string.Join(", ", names.inputs)}. Constants: {string.Join(", ", names.constants)}"),
         preview(battle, at, names));

      void set(string text, JsonArray? range)
      {
         edit("Generation expression", () => Generation.set_derived(project, at, text, range));
      }
   }

   private Group preview(BattleProject battle, int at, ExpressionNames names)
   {
      List<string> all = battle.names(BattleKinds.SPECIES);
      species = species is not null && all.Contains(species) ? species : null;
      List<string> shown = names.inputs.Where(name => name != GenerationCompiler.ELEMENT).ToList();
      OrderedDictionary<string, long> usual = Generation.species_values(battle, species);
      Dictionary<string, long> values = shown.ToDictionary(
         name => name, name => inputs.TryGetValue(name, out long typed) ? typed : usual.GetValueOrDefault(name));
      string result;

      try
      {
         result = "= " + Generation.preview(battle, at, values, element,
                                            species).ToString(CultureInfo.InvariantCulture);
      }
      catch (DocumentError error)
      {
         result = error.Message;
      }

      return Fields.group("Preview (derived entries: rules::derive())",
         Fields.row(
            Fields.optional_choice("Species", all, species, name => then(() =>
            {
               species = name;
               usual.Keys.ToList().ForEach(key => inputs.Remove(key));
            })),
            Fields.number("Element", (long)element, 0, MAX_ELEMENT, value => then(() => element = (int)value))),
         new Table([new TableColumn("Input"), new TableColumn("Value", CellKind.Text)],
                   shown.Select(IReadOnlyList<TableCell> (name) => [name, Fields.shown(values[name])]).ToList())
         {
            key = "inputs", commit = (row, _, text) => then(() => inputs[shown[row]] =
                                                            RecordValues.number_of(text) ?? 0),
         },
         new Label(result) { selectable = true, key = "result" });
   }

   private void then(Action change)
   {
      change();
      refresh();
   }
}
