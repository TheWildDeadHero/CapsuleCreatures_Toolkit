using Jade.Core.Documents;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Cli;

/// <summary>
/// Runs the map editor's actions from JSON: {"action": NAME, ...}. Each one is what a click in the editor does, so a
/// script and a user get the same files.
/// </summary>
internal static class MapActions
{
   /// <summary>Runs one action.</summary>
   public static void run(MapSession session, JsonObject action)
   {
      string name = action.text("action") ?? throw new DocumentError("an action needs an \"action\" name");

      switch (name)
      {
         case "apply":
            session.select_layer((int?)(action.get("layer") as long?));
            session.select_tool(Enum.Parse<MapTool>(text(action, "tool"), true));

            if (action.array("stamp") is JsonArray rows)
            {
               session.select_stamp(new Stamp(rows.OfType<JsonArray>().Select(row => row.Select(n => n as string))));
            }

            if (action.text("field") is string field)
            {
               session.select_field(Enum.Parse<AttributeField>(field, true));
               session.select_value(action.integer("value", 0));
               session.select_behavior(action.text("behavior"));
            }

            session.apply(cells(action));
            break;

         case "paint_border":
            session.select_layer((int)action.integer("layer", 0));
            session.select_tool(Enum.Parse<MapTool>(text(action, "tool"), true));
            session.paint_border(cells(action));
            break;

         case "resize_border":
            session.resize_border((int)action.integer("w", 1), (int)action.integer("h", 1));
            break;

         case "add_layer":
            session.add_layer((int)action.integer("bg", 0));
            break;

         case "remove_layer":
            session.select_layer((int)action.integer("layer", 0));
            session.remove_layer();
            break;

         case "set_layer":
            session.select_layer((int)action.integer("layer", 0));
            session.set_layer((int)action.integer("bg", 0), (int)action.integer("priority", 0),
                              text(action, "purpose"));
            break;

         case "set_tilesets":
            session.set_tilesets(action.array("tilesets")?.OfType<string>() ?? []);
            break;

         case "set_uses_all":
            session.set_uses_all(action.get("all") is true);
            break;

         case "set_backdrop":
            session.set_backdrop(text(action, "color"));
            break;

         case "trim":
            session.trim();
            break;

         case "undo":
            session.undo();
            break;

         case "redo":
            session.redo();
            break;

         default:
            throw new DocumentError($"unknown action {JsonText.repr(name)}");
      }
   }

   private static string text(JsonObject action, string key)
   {
      return action.text(key) ?? throw new DocumentError($"{action.text("action")} needs {JsonText.repr(key)}");
   }

   private static List<Cell> cells(JsonObject action)
   {
      return (action.array("cells") ?? []).Select(c => c is JsonArray and [long x, long y]
                                                     ? new Cell((int)x, (int)y)
                                                     : throw new DocumentError("cells are [x, y]")).ToList();
   }
}
