using Jade.Core.Battles;
using Jade.Core.Battles.Previews;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The formats: how many battlers stand where.</summary>
internal sealed class FormatsPanel : BattlePanel
{
   private const int X_COLUMN = 2;
   private const double ZOOM = 1.5;

   private readonly EntryPart formats;

   /// <summary>Makes the panel.</summary>
   public FormatsPanel(BattlePage page) : base(page)
   {
      formats = new EntryPart(this, "format", Formats.names)
      {
         add = (battle, name) => Formats.add(battle, name),
         copy = (battle, name, made) => Formats.add(battle, made, name),
         rename = (battle, old, name) => BattleEntries.rename(battle, Formats.KEY, old, name), remove = Formats.remove,
         move = (battle, name, by) => BattleEntries.move(battle, Formats.KEY, name, by),
      };
   }

   /// <inheritdoc/>
   public override string id => "formats";

   /// <inheritdoc/>
   public override string title => "Formats";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Column(
         Fields.note($"A format puts {TurnCompiler.MIN_SIDES}-{TurnCompiler.MAX_SIDES} sides on the field, at most " +
                     $"{TurnCompiler.MAX_POSITIONS} positions in all, numbered side by side. Each position has a " +
                     $"screen place; each side's presenters stand at its stand (default: its first position)."),
         formats.beside(battle, name => form(battle, name)));
   }

   private Column form(BattleProject battle, string name)
   {
      FormatRow row = Formats.rows(battle).First(one => one.name == name);
      List<int> counts = row.sides.Select(side => side.Count).ToList();
      List<string> places = row.layout.Select((_, q) => side_of(row, q)).ToList();
      return Fields.column(
         new Label(name, TextStyle.Heading), sides(name, counts),
         Fields.row(
            Fields.choice("Range", TurnCompiler.FORMAT_RANGES, row.range, value => set(name, Formats.RANGE, value)),
            Fields.choice("Target fainted", TurnCompiler.ON_TARGET_FAINTED, row.on_target_fainted,
                          value => set(name, Formats.FAINTED, value)),
            Fields.optional($"Most per {word("party")}", row.party_max, 1, Record.party_size(battle),
                            value => set(name, Formats.PARTY_MAX, value), "party size")),
         new Row(
            new Column(new Label("Screen places"),
                       points(name, Formats.LAYOUT, ["Position", "Side"], row.layout, places)),
            new Column(new Label("Presenter stands", row.has_stands ? TextStyle.Normal : TextStyle.Muted)
                       { tip = row.has_stands ? null : "engine default (the manifest leaves it out)" },
                       points(name, Formats.STANDS, ["Side", ""], row.stands, []),
                       new Button("At first positions",
                                  () => edit("Format stands", () => Formats.clear_stands(project, name)))
                       {
                          enabled = row.has_stands,
                          tip = "Drop the format's own stands: each side stands at its first position",
                       })) { wraps = true },
         new Canvas(PresenterPreview.SCREEN_WIDTH, PresenterPreview.SCREEN_HEIGHT, (battle.revisions, name),
                    () => StageDrawing.of(row.layout, row.stands)) { zoom = ZOOM, key = "stage" },
         row.problem is string problem ? new Label(problem, TextStyle.Error)
            : Fields.note($"{name}: {row.positions} positions"));
   }

   private static string side_of(FormatRow row, int position)
   {
      int side = row.sides.FindIndex(one => one.Contains(position));
      return side < 0 ? "?" : Fields.shown((long)side);
   }

   private Row sides(string name, List<int> counts)
   {
      return Fields.row(
      [
         Fields.number("Sides", (long)counts.Count, TurnCompiler.MIN_SIDES, TurnCompiler.MAX_SIDES, value => set_sides(
            [.. counts.Take((int)value), .. Enumerable.Repeat(1, Math.Max(0, (int)value - counts.Count))])),
         new Label("positions per side:"),
         .. counts.Select((count, i) => Fields.number(
            $"Side {i}", (long)count, 1, TurnCompiler.MAX_POSITIONS,
            value => set_sides(counts.Select((one, k) => k == i ? (int)value : one).ToList()))),
      ]);

      void set_sides(List<int> wanted) => edit("Format sides", () => Formats.set_sides(project, name, wanted));
   }

   private Table points(string name, string what, string[] headers, List<(long x, long y)> places, List<string> sides)
   {
      return new Table(
         [.. headers.Select(title => new TableColumn(title)), new TableColumn("X", CellKind.Text),
          new TableColumn("Y", CellKind.Text)],
         places.Select(IReadOnlyList<TableCell> (one, i) =>
            [Fields.shown((long)i), sides.ElementAtOrDefault(i) ?? "", Fields.shown(one.x),
             Fields.shown(one.y)]).ToList())
      {
         key = what, commit = (row, column, text) =>
         {
            if (Fields.typed(text) is not long value)
            {
               report("Screen coordinates are whole numbers.");
               return;
            }

            (long x, long y) = places[row];
            edit("Format place", () => Formats.set_place(project, name, what, row, column == X_COLUMN ? value : x,
                                                         column == X_COLUMN ? y : value));
         },
      };
   }

   private void set(string name, string key, object? value)
   {
      edit($"Format {key}", () => Formats.set(project, name, key, value));
   }
}
