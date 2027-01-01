using Jade.Core.Compilers.Overworld;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>What the Override sets tab chose, for its map tool and overlay.</summary>
internal sealed class OverrideChoice
{
   private const string LETTER = "O";
   private static readonly (byte, byte, byte, byte) chosen_color = (230, 60, 200, 140);
   private static readonly (byte, byte, byte, byte) other_color = (150, 90, 220, 90);

   /// <summary>The map of the set, or null.</summary>
   public string? map { get; set; }

   /// <summary>The set, or null.</summary>
   public string? set { get; set; }

   /// <summary>The layer painted on.</summary>
   public int layer { get; set; }

   /// <summary>The metatile painted, or null for nothing.</summary>
   public string? metatile { get; set; }

   /// <summary>Marks the sets' cells on the map.</summary>
   public AddedOverlay overlay => new("Override sets", session =>
   {
      Dictionary<Cell, bool> marks = [];
      string? chosen = map == session.map_name ? set : null;

      foreach (JsonObject one in session.map is JsonObject data ? OverrideSets.sets(data) : [])
      {
         foreach (JsonObject cell in one.array("cells")?.objects() ?? [])
         {
            if (Cells.of(cell.get("cell")) is Cell at)
            {
               marks[at] = marks.GetValueOrDefault(at) || one.text("name") == chosen;
            }
         }
      }

      return (cell, _) => marks.TryGetValue(cell, out bool is_chosen)
         ? new CellMark(is_chosen ? chosen_color : other_color, LETTER)
         : null;
   });

   /// <summary>The sets a cell is in.</summary>
   public static string? hover_text(MapSession session, Cell at)
   {
      List<string> found = [];

      foreach (JsonObject one in session.map is JsonObject data ? OverrideSets.sets(data) : [])
      {
         foreach (JsonObject cell in (one.array("cells")?.objects() ?? []).Where(c => Cells.of(c.get("cell")) == at))
         {
            string what = cell.get("entries") is not null ? "entries" : Rules.text_of(cell.get("metatile"));
            found.Add($"override set {one.text("name")}: layer {cell.integer("layer", 0)} -> {what}");
         }
      }

      return found.Count > 0 ? string.Join("; ", found) : null;
   }
}

/// <summary>Paints the cells of the chosen override set.</summary>
/// <param name="choice">What the tab chose.</param>
internal sealed class OverrideTool(OverrideChoice choice) : AddedTool
{
   private static readonly string[] actions = ["Paint the chosen set's cells", "Take cells out of the set"];
   private bool takes_out;

   /// <inheritdoc/>
   public override string label => "Override sets";

   /// <inheritdoc/>
   public override string tip => "Drag over cells: they join the override set chosen on the Override sets tab, " +
                                 "showing its metatile on its layer when a script applies the set (or are taken out " +
                                 "of the set)";

   /// <inheritdoc/>
   public override StrokeShape shape => StrokeShape.Rectangle;

   /// <inheritdoc/>
   public override void apply(MapSession session, IReadOnlyList<Cell> cells)
   {
      if (session.map is not JsonObject data || choice.set is not string name || choice.map != session.map_name ||
          !OverrideSets.names(data).Contains(name))
      {
         session.tell("Choose an override set of this map first (Override sets tab)");
      }
      else if (takes_out)
      {
         session.edit("Erase override cells", map => OverrideSets.erase(map, name, cells, choice.layer));
      }
      else
      {
         session.edit("Paint override cells", map => OverrideSets.paint(map, name, cells, choice.layer,
                                                                        choice.metatile));
      }
   }

   /// <inheritdoc/>
   public override Node options(MapSession session, Action refresh)
   {
      return new Choice(null, actions, takes_out ? 1 : 0, i =>
      {
         takes_out = i == 1;
         refresh();
      });
   }
}
