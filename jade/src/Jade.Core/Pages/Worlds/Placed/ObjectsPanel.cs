using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The Objects tab: a map's people, items and boulders, with their pages.</summary>
public sealed partial class ObjectsPanel : MapTabPanel
{
   private const string NONE = "";
   private const double LIST_WEIGHT = 3;
   private const double FORM_WEIGHT = 2;

   private static readonly TableColumn[] columns = [new("ID"), new("Name"), new("Cell"), new("What")];
   private static readonly string[] view_sides = ["left", "right", "up", "down"];
   private static readonly int[] default_view = [9, 10, 7, 9];

   private readonly ObjectChoice choice = new();
   private readonly RouteBox route_box;
   private readonly RouteBox page_route_box;
   private Cell cell;
   private int picked_page = -1;
   private string? shifted;

   /// <summary>Creates the tab.</summary>
   /// <param name="page">The page it is on.</param>
   /// <param name="additions">Where it adds its map tool, overlay, hover text and check.</param>
   public ObjectsPanel(WorldPage page, MapAdditions additions) : base(page)
   {
      route_box = new RouteBox("route", refresh, (text, repeats, skips) => set_route(text, repeats, skips, null));
      page_route_box = new RouteBox("page route", refresh,
                                    (text, repeats, skips) => set_route(text, repeats, skips, picked_page));
      additions.tools.Add(new ObjectTool(choice));
      additions.overlays.Add(ObjectChoice.overlay);
      additions.hover_texts.Add(ObjectChoice.hover_text);
      additions.checks.Add(ObjectEdits.notices);
   }

   /// <inheritdoc/>
   public override string id => "objects";

   /// <inheritdoc/>
   public override string title => "Objects";

   private (int index, JsonObject data)? chosen => choice.of(map?.data, map_name);

   /// <inheritdoc/>
   protected override void map_changed()
   {
      choice.clear();
      (picked_page, shifted) = (-1, null);
   }

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      if (map is not Document document)
      {
         return new Column(map_row(open), new Label("This world has no map to show."));
      }

      Compiled<ScriptNames> names = open.names();
      List<JsonObject> objects = ObjectEdits.of(document.data);
      (int index, JsonObject data)? shown = chosen;

      if (shown is { } one)
      {
         cell = Cells.of(one.data.get("at")) ?? cell;
         picked_page = picked_page < ObjectEdits.pages(one.data).Count ? picked_page : -1;
      }

      return new Split(
         true, new Column(
            map_row(open), view_row(document),
            new Table(columns, objects.Select(object_row).ToList())
            {
               key = "objects", weight = 1, selected_row = shown?.index ?? -1, select = (row, _) => pick(objects, row),
            },
            new Row(new Button("Add object", add)
                    {
                       tip = "A new object at the cell in the form (or use the Objects map tool to click one)",
                    },
                    new Button("Remove", remove)
                    {
                       tip = "Remove the chosen object (the local IDs after it move down by one)",
                    }),
            shifted is null ? null : new Label(shifted, TextStyle.Warning) { key = "shifted" },
            new Label(MapNotice.lines(ObjectEdits.notices(open, map_name!), "No object problems.")) { key =
                                                                                                     "problems" })
         {
            weight = LIST_WEIGHT,
         },
         new Scroll(new Column(new Group("Chosen object",
                                         shown is { } picked ? form(open, names, picked.data) : empty_form()),
                               shown is { } owner ? new Group("Pages (the last whose conditions all hold applies)",
                                                              pages_form(open, names, owner.data)) : null))
         {
            weight = FORM_WEIGHT,
         });
   }

   private static IReadOnlyList<TableCell> object_row(JsonObject data, int index)
   {
      string at = Cells.of(data.get("at")) is Cell found ? $"{found.x},{found.y}" : "?,?";
      return [$"{index}", Rules.text_of(data.get("name")), at, ObjectText.describe(data)];
   }

   private Row view_row(Document document)
   {
      IReadOnlyList<int>? view = ObjectEdits.view(document.data);

      void set(IReadOnlyList<int>? sides) => edit_map("Object view", data => ObjectEdits.set_view(data, sides));

      return new Row([
         new Check("Object view", view is not null, on => set(on ? default_view : null))
         {
            tip = "Objects spawn when the player comes this close (cells left, right, up, down) and go when both " +
                  "they " +
                  $"and their start are outside; a map with a view may list up to {ObjectCompiler.MAX_VIEW_OBJECTS} " +
                  $"objects, one without at most {ObjectCompiler.MAX_OBJECTS}",
         },
         .. view_sides.Select((side, i) => FormParts.number(
            null, (long)(view is not null && i < view.Count ? view[i] : 0), 0, MapCompiler.MAX_VIEW_CELLS,
            n => set(view_sides.Select((_, k) => k == i ? n : view is not null && k < view.Count ? view[k]
                                       : 0).ToList())) with
            {
               key = $"view {side}", tip = $"cells {side} of the player", enabled = view is not null,
            }),
         new Check("Stacked objects", ObjectEdits.are_stacked(document.data),
                   on => edit_map("Stacked objects", data => ObjectEdits.set_stacked(data, on)))
         {
            tip = "Objects may share a cell (data whose flags keep one of them there at a time)",
         },
      ])
      {
         wraps = true,
      };
   }

   private Column empty_form()
   {
      return new Column(new Label("Choose an object, or add one.", TextStyle.Muted),
                        FormParts.cell("Cell (x, y)", cell, to =>
                        {
                           cell = to;
                           refresh();
                        }));
   }

   private void pick(List<JsonObject> objects, int row)
   {
      if (row >= 0 && row < objects.Count)
      {
         choice.select(map_name, row, objects[row].text("name"));
         (picked_page, shifted) = (-1, null);
         refresh();
      }
   }

   private void add()
   {
      edit_map("Add object", data =>
      {
         int index = ObjectEdits.add(data, cell);
         choice.select(map_name, index, ObjectEdits.of(data)[index].text("name"));
         (picked_page, shifted) = (-1, null);
      });
   }

   private void remove()
   {
      if (chosen is not { } one)
      {
         explain("Remove", "object");
         return;
      }

      List<string> later = [];

      if (edit_map("Remove object", data => later = ObjectEdits.remove(data, one.index)))
      {
         choice.clear();
         shifted = later.Count == 0 ? null : $"Local IDs after {one.index} moved down by one " +
                                             $"({string.Join(", ", later)}); scripts naming them by number must " +
                                             $"follow.";
         refresh();
      }
   }
}
