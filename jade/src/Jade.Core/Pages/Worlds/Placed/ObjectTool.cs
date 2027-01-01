using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The object chosen on the Objects tab or placed last, for the tab, its map tool and its overlay.</summary>
internal sealed class ObjectChoice
{
   private const string SPOTTER = "spotter";
   private static readonly (byte, byte, byte, byte) object_color = (170, 80, 220, 140);
   private static readonly (byte, byte, byte, byte) spotter_color = (230, 40, 40, 150);
   private static readonly (byte, byte, byte, byte) sight_color = (230, 40, 40, 60);

   private static readonly Dictionary<string, string> arrows = new()
   {
      ["down"] = "v", ["up"] = "^", ["left"] = "<", ["right"] = ">",
   };

   private (string? map, int index, string? name)? chosen;

   /// <summary>Draws the objects, the way they face and what spotters see.</summary>
   public static AddedOverlay overlay => new("Map objects", session =>
   {
      List<JsonObject> objects = session.map is JsonObject map ? ObjectEdits.of(map) : [];
      ILookup<Cell, JsonObject> marks = objects.Where(o => Cells.of(o.get("at")) is not null)
                                               .ToLookup(o => Cells.of(o.get("at"))!.Value);
      HashSet<Cell> seen = objects.SelectMany(ObjectEdits.sight_cells).ToHashSet();
      return (cell, _) =>
      {
         if (!marks.Contains(cell))
         {
            return seen.Contains(cell) ? new CellMark(sight_color, null) : null;
         }

         bool is_spotter = marks[cell].Any(o => o.child(SPOTTER) is not null);
         return new CellMark(is_spotter ? spotter_color : object_color, string.Concat(marks[cell].Select(letter)));
      };
   });

   /// <summary>Chooses an object.</summary>
   public void select(string? map, int index, string? name) => chosen = (map, index, name);

   /// <summary>Chooses none.</summary>
   public void clear() => chosen = null;

   /// <summary>The object chosen, or null when it is of another map or gone.</summary>
   public (int index, JsonObject data)? of(JsonObject? map, string? map_name)
   {
      if (map is null || chosen is not { } one || one.map != map_name)
      {
         return null;
      }

      List<JsonObject> objects = ObjectEdits.of(map);
      return one.index < objects.Count && (one.name is null || objects[one.index].text("name") == one.name)
         ? (one.index, objects[one.index])
         : null;
   }

   /// <summary>The objects on a cell.</summary>
   public static string? hover_text(MapSession session, Cell at)
   {
      List<(int index, JsonObject data)> here = session.map is JsonObject map ? ObjectEdits.at(map, at) : [];
      return here.Count == 0 ? null : string.Join("; ", here.Select(
         o => $"object {o.index} {o.data.text("name")}: {ObjectText.describe(o.data)}"));
   }

   private static string letter(JsonObject data)
   {
      return (data.child(SPOTTER) is null ? "O" : "S") + arrows.GetValueOrDefault(data.text("facing") ?? "down", "");
   }
}

/// <summary>Places, moves and removes objects by clicks on the map.</summary>
/// <param name="choice">The object chosen.</param>
internal sealed class ObjectTool(ObjectChoice choice) : AddedTool
{
   private enum Doing
   {
      Place,
      Move,
      Remove,
   }

   private static readonly string[] actions =
      ["Place a new object", "Move the selected object here", "Remove the objects here"];

   private Doing action;

   /// <inheritdoc/>
   public override string label => "Objects";

   /// <inheritdoc/>
   public override string tip => "Click a cell: place an object there (then fill it in on the Objects tab), move the " +
                                 "object chosen on the Objects tab (or the one placed last) there, or remove the " +
                                 "objects on it";

   /// <inheritdoc/>
   public override StrokeShape shape => StrokeShape.Click;

   /// <inheritdoc/>
   public override void apply(MapSession session, IReadOnlyList<Cell> cells)
   {
      if (session.map is not JsonObject data || cells.Count == 0)
      {
         return;
      }

      Cell at = cells[0];

      switch (action)
      {
         case Doing.Place:
            place(session, at);
            break;

         case Doing.Move when choice.of(data, session.map_name) is { } chosen:
            session.edit("Move object", map => ObjectEdits.move(map, chosen.index, at));
            break;

         case Doing.Move:
            session.tell("Choose an object of this map first: on the Objects tab, or place one");
            break;

         default:
            remove(session, ObjectEdits.at(data, at), at);
            break;
      }
   }

   /// <inheritdoc/>
   public override Node options(MapSession session, Action refresh)
   {
      return new Choice(null, actions, (int)action, i =>
      {
         action = (Doing)i;
         refresh();
      }) { key = "action" };
   }

   private void place(MapSession session, Cell at)
   {
      bool is_placed = false;
      session.edit("Add object", map =>
      {
         int index = ObjectEdits.add(map, at);
         choice.select(session.map_name, index, ObjectEdits.of(map)[index].text("name"));
         is_placed = true;
      });

      if (is_placed)
      {
         session.tell($"object added at {at.x},{at.y}: fill it in on the Objects tab");
      }
   }

   private void remove(MapSession session, List<(int index, JsonObject data)> here, Cell at)
   {
      if (here.Count == 0)
      {
         session.tell($"No objects at {at.x},{at.y}");
         return;
      }

      List<string> shifted = [];
      session.edit("Remove object", map =>
      {
         // The last first, so the numbers of the others stay.
         foreach ((int index, _) in here.OrderByDescending(o => o.index))
         {
            shifted = ObjectEdits.remove(map, index);
         }
      });
      choice.clear();

      if (shifted.Count > 0)
      {
         session.tell($"Local IDs after it moved down ({string.Join(", ", shifted)}); scripts naming them by number " +
                      "must follow");
      }
   }
}
