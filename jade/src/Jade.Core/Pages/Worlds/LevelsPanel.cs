using System.Text.Json;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The Levels tab: which elevations stand on the same ground.</summary>
/// <param name="page">The page it is on.</param>
public sealed class LevelsPanel(WorldPage page) : WorldPanel(page)
{
   private const int NAME = 1;
   private const int MEETS = 2;
   private const int ON_ARRIVE = 4;
   private const int PRIORITY = 5;

   private static readonly TableColumn[] columns =
   [
      new("#"), new("Name", CellKind.Text), new("Meets (as written)", CellKind.Text), new("Meets"),
      new("On arrive", CellKind.Choice) { options = ElevationLevels.ON_ARRIVE },
      new("Sprite priority", CellKind.Choice)
      {
         options = Enumerable.Range(0, MapFormat.MAX_PRIORITY + 1).Select(p => $"{p}").ToList(),
      },
   ];

   /// <inheritdoc/>
   public override string id => "levels";

   /// <inheritdoc/>
   public override string title => "Levels";

   /// <inheritdoc/>
   public override Document? undo_document => world?.file;

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      bool are_default = ElevationLevels.are_default(open.file.data);
      return new Column(
         new Label($"A cell's elevation is one of {WorldSettings.ELEVATIONS} levels. Movers on two levels meet when " +
                   "either level names the other (\"all\": every level; \"same\": only itself; or a list such as " +
                   "1, bridge). Arriving on a \"keep\" level keeps the mover's own level (bridges)."),
         new Label(are_default ? "The engine's default rule (the world has no levels of its own)."
                               : "The world's own levels.") { key = "state" },
         new Table(columns, ElevationLevels.rows(open.file.data).Select(row => cells(row, are_default)).ToList())
         {
            key = "levels", weight = 1, commit = commit,
         },
         new Row(new Button("Engine default", () => edit_world("Default levels", data => ElevationLevels.reset(data)))
         {
            tip = "The engine's default rule (0 meets all, 15 meets all and keeps, the rest themselves)",
         }),
         FormParts.problem(ElevationLevels.problem(open.file.data)));
   }

   private static List<TableCell> cells(LevelRow row, bool are_default)
   {
      TextStyle style = are_default ? TextStyle.Muted : TextStyle.Normal;
      string meets = row.meets as string ?? JsonText.repr(row.meets);
      return new[]
      {
         $"{row.index}", Rules.text_of(row.name), meets, string.Join(", ", row.met), Rules.text_of(row.on_arrive),
         Rules.text_of(row.priority),
      }.Select(text => new TableCell(text) { style = style }).ToList();
   }

   private void commit(int row, int column, string text)
   {
      switch (column)
      {
         case NAME:
            edit_world("Rename level", data => ElevationLevels.rename(data, row, text));
            break;

         case MEETS:
            set(row, "meets", parsed(text));
            break;

         case ON_ARRIVE:
            set(row, "on_arrive", text);
            break;

         case PRIORITY:
            set(row, "priority", long.Parse(text));
            break;
      }
   }

   private void set(int row, string key, object? value)
   {
      edit_world("Level", data => ElevationLevels.set(data, row, key, value));
   }

   /// <summary>What was typed: "all", "same", a list in brackets, or levels between commas.</summary>
   private static object? parsed(string text)
   {
      text = text.Trim();

      if (ElevationLevels.MEETS.Contains(text))
      {
         return text;
      }

      object? value;

      try
      {
         value = JsonText.parse(text);
      }
      catch (JsonException)
      {
         value = new JsonArray(text.Split(',', StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries));
      }

      return value is JsonArray listed
         ? new JsonArray(listed.Select(v => v is string word && long.TryParse(word, out long level) ? level : v))
         : value;
   }
}
