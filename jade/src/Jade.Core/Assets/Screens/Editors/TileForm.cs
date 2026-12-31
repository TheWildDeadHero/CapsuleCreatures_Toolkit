using System.Text.Json;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Screens.Editors;

/// <summary>Changes the asset that is shown.</summary>
/// <param name="label">The step's name.</param>
/// <param name="edits">The edits: the manifest and the asset's key.</param>
/// <returns>Whether it was changed.</returns>
internal delegate bool GraphicsEdit(string label, Action<Document, string> edits);

/// <summary>The fields of tiles.</summary>
/// <param name="edit">Changes the asset.</param>
/// <param name="export">Writes the sheet as a picture.</param>
/// <param name="refresh">Shows the panel again.</param>
internal sealed class TileForm(GraphicsEdit edit, Action export, Action refresh)
{
   private const int MAX_CANVAS = 512;
   private const int SHAPE_LINES = 14;

   private static readonly (string label, int bpp)[] depths =
      [("4bpp (16 colours, a bank)", ScreenTiles.BPP_4), ("8bpp (256 colours)", ScreenTiles.BPP_8)];

   private string? json_problem;
   private string? typed;

   /// <summary>Forgets a text that was not applied: another asset is shown.</summary>
   public void reset() => (json_problem, typed) = (null, null);

   /// <summary>The form.</summary>
   public Node view(JsonObject asset)
   {
      bool is_file = asset.ContainsKey("data");
      int bpp = (int)asset.integer("bpp", ScreenTiles.BPP_4);
      return new Column(
         new Label($"Source: {(is_file ? $"data file {asset.text("data")}" : "shapes drawn on a canvas")}") { key = "source" },
         new Choice("Colours", depths.Select(d => d.label).ToList(), Array.FindIndex(depths, d => d.bpp == bpp),
                    i => set("bpp", (long)depths[i].bpp)),
         new NumberField("Sheet columns", asset.get("columns") as long?, 0, byte.MaxValue,
                         n => set("columns", n == 0 ? null : (long)n))
         {
            placeholder = "(not recorded)", clear = () => set("columns", null),
         },
         new Row(size(asset, "Canvas", "width", is_file), size(asset, "x", "height", is_file), new Label("pixels")),
         new NumberField("Fill index", asset.integer("fill", 0), 0, byte.MaxValue, n => set("fill", (long)n))
         {
            enabled = !is_file,
         },
         blocks(asset, is_file), shapes(asset, is_file),
         new Button("Export PNG...", export)
         {
            tip = "The sheet as an indexed PNG in the preview's palette (import it back after painting)",
         });
   }

   private bool set(string name, object? value)
   {
      return edit($"Set {name}", (manifest, key) => ScreenGraphics.set_fields(manifest, key, (name, value)));
   }

   private NumberField size(JsonObject asset, string label, string name, bool is_file)
   {
      return new NumberField(label, asset.integer(name, Tile.SIZE), Tile.SIZE, MAX_CANVAS, n => set(name, (long)n))
      {
         key = name, step = Tile.SIZE, enabled = !is_file,
      };
   }

   private Row blocks(JsonObject asset, bool is_file)
   {
      List<long> sides = asset.array("block")?.OfType<long>().ToList() ?? [];
      bool is_used = asset.array("block") is not null;
      (long w, long h) = sides is [long across, long down] ? (across, down) : (1, 1);
      bool cut(bool on, long columns, long rows) => set("block", on ? new JsonArray([columns, rows]) : null);
      return new Row(
         new Check("cut by blocks (sprite frames)", is_used, on => cut(on, w, h)) { enabled = !is_file },
         new NumberField(null, w, 1, MAX_CANVAS / Tile.SIZE, n => cut(is_used, (long)n, h))
         {
            key = "block columns", enabled = !is_file && is_used,
         },
         new Label("x"),
         new NumberField(null, h, 1, MAX_CANVAS / Tile.SIZE, n => cut(is_used, w, (long)n))
         {
            key = "block rows", enabled = !is_file && is_used,
         },
         new Label("tiles")) { wraps = true };
   }

   private TextField shapes(JsonObject asset, bool is_file)
   {
      return new TextField("Shapes", typed ?? JsonText.format(asset.array("shapes") ?? []), apply)
      {
         key = "shapes", lines = SHAPE_LINES, mono = true, read_only = is_file,
         problem = is_file ? "a data file's tiles have no shapes" : json_problem,
         tip = "asset_compiler's shapes (rect, frame, circle, ring, ellipse, gradients, stripes, checker, dots ...) drawn " +
               "in order with palette indices",
      };
   }

   private void apply(string text)
   {
      try
      {
         object? shapes = JsonText.parse(text);
         reset();

         if (!edit("Tile shapes", (manifest, key) => ScreenGraphics.set_shapes(manifest, key, shapes)))
         {
            typed = text;
         }
      }
      catch (JsonException e)
      {
         // What was typed stays, so it can be corrected.
         (json_problem, typed) = ($"JSON error: {e.Message}", text);
      }

      refresh();
   }
}
