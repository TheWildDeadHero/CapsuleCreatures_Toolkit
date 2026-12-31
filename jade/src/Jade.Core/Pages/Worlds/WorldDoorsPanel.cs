using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Drawing;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The Doors and draw order tab: doors by metatile, and which of two sprites is in front.</summary>
/// <param name="page">The page it is on.</param>
public sealed class WorldDoorsPanel(WorldPage page) : WorldPanel(page)
{
   private const int SCREEN_W = 240;
   private const int SCREEN_H = 160;
   private const int CELL = 16;
   private const int SPRITE_W = 16;
   private const int SPRITE_H = 32;
   private const int SPRITE_X = 104;
   private const int SPRITE_STEP = 8;
   private const double PREVIEW_ZOOM = 2;
   private const double BINDINGS_WEIGHT = 2;
   private const double ORDER_WEIGHT = 3;

   private static readonly (byte, byte, byte) ground_color = (88, 168, 56);
   private static readonly (byte, byte, byte) row_color = (48, 48, 48);
   private static readonly (byte, byte, byte) edge_color = (32, 32, 32);
   private static readonly (byte, byte, byte)[] sprite_colors = [(64, 104, 224), (232, 144, 48)];
   private static readonly string[] sprite_names = ["A", "B"];
   private static readonly string[] power_fields = ["row_pixels", "wrap"];

   private static readonly (string field, string tip)[] order_fields =
   [
      ("bias", "Pixels added to the bottom edge first"), ("rows", "Rows counted from (the row is subtracted)"),
      ("row_step", "Sub-priority steps per row"), ("add", "Added last"),
      ("row_pixels", "Pixels per row (a power of two)"),
      ("wrap", "Pixels of (edge + bias) kept (a power of two up to 256: a wrapping 8-bit screen row)"),
   ];

   /// <summary>The compared sprites' row and elevation.</summary>
   private readonly (int row, int elevation)[] compared = [(6, 3), (5, 3)];

   private int picked = -1;
   private string tileset = WorldLinks.ANY_TILESET;
   private string metatile = "";
   private string door = "";

   /// <inheritdoc/>
   public override string id => "doors_draw_order";

   /// <inheritdoc/>
   public override string title => "Doors and draw order";

   /// <inheritdoc/>
   public override Document? undo_document => world?.file;

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      return new Split(true, new Group("Door bindings by metatile", bindings_view(open)) { weight = BINDINGS_WEIGHT },
                       new Split(true, new Group("Object draw order", new Scroll(rule_view(open))) { weight = 1 },
                                 new Group("Preview: two objects", new Scroll(preview_view(open))) { weight = 1 })
                       {
                          weight = ORDER_WEIGHT,
                       });
   }

   // -- doors by metatile -----------------------------------------------------------------------------------------

   private Column bindings_view(World open)
   {
      List<JsonObject> bindings = WorldDoors.bindings(open.file.data);
      picked = picked < bindings.Count ? picked : -1;
      IEnumerable<string> shown = tileset == WorldLinks.ANY_TILESET ? open.tileset_names : [tileset];
      return new Column(
         new Label("Every cell showing the metatile (on any layer) is the anchor (bottom-left cell) of the door. A " +
                   "warp's own door (Events tab) wins on its cell."),
         new Table([new("Tileset"), new("Metatile"), new("Door")], bindings.Select(cells).ToList())
         {
            key = "bindings", weight = 1, selected_row = picked, select = (row, _) => pick(bindings, row),
         },
         Choice.of("Tileset", [WorldLinks.ANY_TILESET, .. open.tileset_names], tileset, name =>
         {
            tileset = name;
            refresh();
         }),
         FormParts.named("Metatile", metatile, shown.SelectMany(open.metatile_names).Distinct().ToList(),
                         name => metatile = name),
         FormParts.named("Door", door, WorldDoors.doors(open), name => door = name) with
         {
            tip = "A door asset (door:NAME) of the game's asset manifest",
         },
         new Row(new Button("Add", add) { tip = "Bind the door to every cell showing the metatile" },
                 new Button("Apply", apply) { tip = "Change the chosen binding to the form's" },
                 new Button("Remove", remove)));
   }

   private static IReadOnlyList<TableCell> cells(JsonObject binding)
   {
      return new[] { "tileset", "metatile", "door" }.Select(key => new TableCell(binding.text(key) ?? "")).ToList();
   }

   private void pick(List<JsonObject> bindings, int row)
   {
      picked = row;

      if (row >= 0 && row < bindings.Count)
      {
         JsonObject binding = bindings[row];
         tileset = binding.text("tileset") ?? WorldLinks.ANY_TILESET;
         (metatile, door) = (binding.text("metatile") ?? "", binding.text("door") ?? "");
      }

      refresh();
   }

   private void add()
   {
      if (edit_world("Add door binding", data => picked = WorldDoors.add(data, tileset, metatile, door)))
      {
         refresh();
      }
   }

   private void apply()
   {
      if (picked < 0)
      {
         explain("Apply door binding", "door binding");
      }
      else
      {
         edit_world("Door binding", data => WorldDoors.set(data, picked, tileset, metatile, door));
      }
   }

   private void remove()
   {
      if (picked < 0)
      {
         explain("Remove door binding", "door binding");
      }
      else
      {
         edit_world("Remove door binding", data => WorldDoors.remove(data, picked));
      }
   }

   // -- the draw order --------------------------------------------------------------------------------------------

   private Column rule_view(World open)
   {
      JsonObject rule = DrawOrder.rule(open.file.data);
      (int lowest, int highest) = DrawOrder.RANGES[DrawOrder.BASE];
      return new Column([
         new Label(DrawOrder.is_set(open.file.data)
                      ? "The world states its rule."
                      : "The world states no rule: the engine's default (lower on screen in front).") { key = "rule" },
         .. order_fields.Select(field => order_field(rule, field.field) with { tip = field.tip }),
         new Label("Base per elevation (added first; higher draws behind)"),
         new Row([.. rule.array(DrawOrder.BASE)!.Select(
            (value, level) => FormParts.number($"{level}", value, lowest, highest, n => set_base(level, n)))])
         {
            wraps = true, key = "bases",
         },
         new Button("Reset to the default rule", () => edit_world("Draw order", DrawOrder.reset))
         {
            tip = "Remove the world's rule: lower on screen in front",
         },
      ]);
   }

   private Node order_field(JsonObject rule, string name)
   {
      (int lowest, int highest) = DrawOrder.RANGES[name];
      void set(long value) => edit_world("Draw order", data => DrawOrder.set(data, name, value));

      if (!power_fields.Contains(name))
      {
         return FormParts.number(name, rule.get(name), lowest, highest, n => set(n));
      }

      List<string> powers = Enumerable.Range(0, int.Log2(highest) + 1).Select(bit => 1 << bit)
                                      .Where(p => p >= lowest).Select(p => $"{p}").ToList();
      return Choice.of(name, powers, Rules.text_of(rule.get(name)), text => set(long.Parse(text)));
   }

   private void set_base(int level, int value)
   {
      edit_world("Draw order", data => DrawOrder.set_base(data, level, value));
   }

   // -- the preview -----------------------------------------------------------------------------------------------

   private Column preview_view(World open)
   {
      JsonObject data = open.file.data;
      (List<OrderedSprite>? ordered, string? problem) = compare(data);
      return new Column(
         sprite_row("A (blue)", 0), sprite_row("B (orange)", 1),
         ordered is null
            ? null
            : new Canvas(SCREEN_W, SCREEN_H, string.Join('|', ordered), () => paint(ordered))
            {
               key = "preview", zoom = PREVIEW_ZOOM,
            },
         ordered is null ? null : new Label(verdict(ordered[0], ordered[1])) { key = "verdict" },
         FormParts.problem(problem));
   }

   private Row sprite_row(string label, int index)
   {
      return new Row(
         new Label(label),
         FormParts.number("row", (long)compared[index].row, 0, SCREEN_H / CELL - 1,
                          n => place(index, compared[index] with { row = n })),
         FormParts.number("elevation", (long)compared[index].elevation, 0, WorldSettings.ELEVATIONS - 1,
                          n => place(index, compared[index] with { elevation = n })));
   }

   private void place(int index, (int row, int elevation) at)
   {
      compared[index] = at;
      refresh();
   }

   private (List<OrderedSprite>? ordered, string? problem) compare(JsonObject data)
   {
      try
      {
         return (DrawOrder.order(DrawOrder.rule(data), compared.Select((at, i) => new OrderedSprite(
            sprite_names[i], (at.row + 1) * CELL, at.elevation, DrawOrder.level_priority(data, at.elevation)))), null);
      }
      catch (Exception e) when (e is ManifestError or DocumentError)
      {
         return (null, e.Message);
      }
   }

   private static string verdict(OrderedSprite front, OrderedSprite back)
   {
      return $"{front.name} is in front: sort key {front.key} (priority {front.priority}, sub-priority {front.sub}) " +
             $"against {back.key} of {back.name} (priority {back.priority}, sub-priority {back.sub}); lower draws in " +
             "front, a tie goes to the lower edge.";
   }

   private static PixelImage paint(List<OrderedSprite> ordered)
   {
      PixelImage image = new(SCREEN_W, SCREEN_H);
      image.fill(new CellArea(0, 0, SCREEN_W, SCREEN_H), ground_color);

      for (int y = 0; y < SCREEN_H; y += CELL)
      {
         image.fill(new CellArea(0, y, SCREEN_W, 1), row_color);
      }

      foreach (OrderedSprite sprite in Enumerable.Reverse(ordered))
      {
         int index = Array.IndexOf(sprite_names, sprite.name);
         CellArea area = new(SPRITE_X + index * SPRITE_STEP, sprite.bottom - SPRITE_H, SPRITE_W, SPRITE_H);
         image.fill(area, sprite_colors[index]);
         image.outline(area, edge_color);
      }

      return image;
   }
}
