using Jade.Core.Compilers.Overworld;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The event chosen on the Events tab or placed last, for the tab, its map tool and its overlay.</summary>
internal sealed class EventChoice
{
   private const string DYNAMIC_MARK = "?";

   private static readonly Dictionary<string, (byte, byte, byte, byte)> colors = new()
   {
      [EventEdits.WARPS] = (60, 120, 255, 130), [EventEdits.TRIGGERS] = (255, 150, 30, 130),
      [EventEdits.SIGNS] = (40, 200, 90, 130),
   };

   private static readonly Dictionary<string, string> letters = new()
   {
      [EventEdits.WARPS] = "W", [EventEdits.TRIGGERS] = "T", [EventEdits.SIGNS] = "S",
   };

   private static readonly Dictionary<string, string> warp_letters = new()
   {
      ["door"] = "D", ["arrow"] = "A", ["none"] = "L",
   };

   private (string? map, string kind, int index, Cell? at)? chosen;

   /// <summary>Draws the events' letters on the map.</summary>
   public static AddedOverlay overlay => new("Map events", session =>
   {
      ILookup<Cell, (string kind, string letter)> marks =
         (session.map is JsonObject map ? EventEdits.all(map) : [])
         .Where(e => Cells.of(e.data.get("at")) is not null)
         .ToLookup(e => Cells.of(e.data.get("at"))!.Value, e => (e.kind, letter(e)));
      return (cell, _) => marks.Contains(cell)
         ? new CellMark(colors[marks[cell].First().kind], string.Concat(marks[cell].Select(m => m.letter)))
         : null;
   });

   /// <summary>Chooses an event.</summary>
   public void select(string? map, string kind, int index, Cell? at) => chosen = (map, kind, index, at);

   /// <summary>Chooses none.</summary>
   public void clear() => chosen = null;

   /// <summary>The event chosen, or null when it is of another map or gone.</summary>
   public PlacedEvent? of(JsonObject? map, string? map_name)
   {
      if (map is null || chosen is not { } one || one.map != map_name)
      {
         return null;
      }

      List<JsonObject> events = EventEdits.of(map, one.kind);
      return one.index < events.Count && (one.at is null || Cells.of(events[one.index].get("at")) == one.at)
         ? new PlacedEvent(one.kind, one.index, events[one.index])
         : null;
   }

   /// <summary>The events on a cell.</summary>
   public static string? hover_text(MapSession session, Cell at)
   {
      List<PlacedEvent> here = session.map is JsonObject map ? EventEdits.at(map, at) : [];
      return here.Count == 0 ? null : string.Join("; ", here.Select(
         e => $"{EventEdits.KINDS[e.kind]} {e.index}: {EventEdits.describe(e.kind, e.data)}"));
   }

   private static string letter(PlacedEvent placed)
   {
      if (placed.kind != EventEdits.WARPS)
      {
         return letters[placed.kind];
      }

      string found = warp_letters.GetValueOrDefault(placed.data.text("trigger") ?? "", letters[placed.kind]);
      return placed.data.text("to") == EventCompiler.DYNAMIC ? found + DYNAMIC_MARK : found;
   }
}

/// <summary>Places, moves and removes events by clicks on the map.</summary>
/// <param name="choice">The event chosen.</param>
internal sealed class EventTool(EventChoice choice) : AddedTool
{
   private enum Doing
   {
      Place,
      Move,
      Remove,
   }

   private static readonly string[] actions =
      ["Place a new", "Move the selected event here", "Remove the events here"];

   private Doing action;
   private string kind = EventEdits.SIGNS;

   /// <inheritdoc/>
   public override string label => "Events";

   /// <inheritdoc/>
   public override string tip => "Click a cell: place a warp, trigger or sign there (then fill it in on the Events " +
                                 "tab), move the event chosen on the Events tab (or the one placed last) there, or " +
                                 "remove the events on it";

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

         case Doing.Move when choice.of(data, session.map_name) is PlacedEvent chosen:
            session.edit($"Move {EventEdits.KINDS[chosen.kind]}", map =>
            {
               EventEdits.move(map, chosen.kind, chosen.index, at);
               choice.select(session.map_name, chosen.kind, chosen.index, at);
            });
            break;

         case Doing.Move:
            session.tell("Choose an event of this map first: on the Events tab, or place one");
            break;

         default:
            remove(session, EventEdits.at(data, at), at);
            break;
      }
   }

   /// <inheritdoc/>
   public override Node options(MapSession session, Action refresh)
   {
      return new Row(new Choice(null, actions, (int)action, i =>
                     {
                        action = (Doing)i;
                        refresh();
                     }) { key = "action" },
                     new Choice(null, EventEdits.KINDS.Values.ToList(), EventEdits.KINDS.Keys.ToList().IndexOf(kind),
                                i =>
                     {
                        kind = EventEdits.KINDS.Keys.ElementAt(i);
                        refresh();
                     })
                     {
                        key = "kind", enabled = action == Doing.Place,
                     });
   }

   private void place(MapSession session, Cell at)
   {
      bool is_placed = false;
      session.edit($"Add {EventEdits.KINDS[kind]}", map =>
      {
         choice.select(session.map_name, kind, EventEdits.add(map, kind, at), at);
         is_placed = true;
      });

      if (is_placed)
      {
         session.tell($"{EventEdits.KINDS[kind]} added at {at.x},{at.y}: fill it in on the Events tab");
      }
   }

   private void remove(MapSession session, List<PlacedEvent> here, Cell at)
   {
      if (here.Count == 0)
      {
         session.tell($"No events at {at.x},{at.y}");
         return;
      }

      session.edit("Events removed", _ =>
      {
         // The last first, so the numbers of the others stay.
         foreach (PlacedEvent one in here.OrderByDescending(e => e.index))
         {
            EventEdits.remove(session.world, session.map_name!, one.kind, one.index);
         }
      });
      choice.clear();
   }
}
