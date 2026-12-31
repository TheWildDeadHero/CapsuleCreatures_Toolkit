using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Drawing;
using Jade.Core.Json;
using Jade.Core.Tilesets;
using Jade.Core.Worlds;

namespace Jade.Cli.Probes;

/// <summary>Edits of tilesets (the Python editor's core/tilesets.py) and the maps that follow them.</summary>
internal static class TilesetProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("tileset.edits", request => edits(request.child("data")!, request.array("edits")!));
      table.add("tileset.frames", request =>
      {
         Tileset made = compile(request);
         return WorldDump.list(made.animations, a => WorldDump.list(
                                  request.array("times")!,
                                     t => WorldDump.numbers(TileAnimations.frames_at(a, (long)t!))));
      });
      table.add("tileset.pictures", request =>
      {
         Tileset made = compile(request);
         int bank = (int)request.integer("bank", 0);
         return WorldDump.list(made.sheets.Keys, name => picture(SheetPictures.sheet(made, name, bank)));
      });
      table.add("world.overviews", request =>
      {
         World world = World.open(request.text("path")!);
         return WorldDump.list(request.array("maps")!.Cast<string>(), name =>
         {
            Compiled<CompiledMap> map = world.compiled_map(name);
            return map.value is null ? map.error : picture(MapOverview.draw(map.value));
         });
      });
      table.add("tileset.saved", request => compile(request).saved_bytes);
      table.add("world.edit_tilesets", edit_world);
   }

   /// <summary>A picture's size and pixels.</summary>
   public static JsonArray picture(PixelImage image)
   {
      return WorldDump.row(image.w, image.h, Convert.ToHexStringLower(image.rgba));
   }

   private static Tileset compile(JsonObject request)
   {
      return TilesetCompiler.compile("t", request.text("path")!, request.child("data")!);
   }

   /// <summary>Runs edits one after another; each gives null or why it was refused, then the result.</summary>
   private static JsonArray edits(JsonObject data, JsonArray list)
   {
      Document document = new(data, "/nowhere/t.json", MapFormat.TILESET_SCHEMA);
      JsonArray outcome = [];

      foreach (JsonArray edit in list.OfType<JsonArray>())
      {
         try
         {
            document.edit("edit", () => apply(document.data, (string)edit[0]!, edit[1..]));
            outcome.Add(null);
         }
         catch (DocumentError e)
         {
            outcome.Add(e.Message);
         }
      }

      outcome.Add(document.data);
      return outcome;
   }

   private static void apply(JsonObject data, string name, List<object?> given)
   {
      string text(int i) => (string)given[i]!;
      int number(int i) => (int)(long)given[i]!;

      switch (name)
      {
         case "add_metatile":
            TilesetEdits.add_metatile(data, text(0), ((JsonArray)given[1]!).Cast<string?>());
            break;
         case "place":
            TilesetEdits.place(data, text(0), number(1), TileText.block(text(2), number(3), number(4), number(5),
                                                                        number(6), given[7] is true, given[8] is true));
            break;
         case "toggle_flip":
            TilesetEdits.toggle_flip(data, text(0), number(1), text(2) == "h");
            break;
         case "rename_metatile":
            TilesetEdits.rename_metatile(data, text(0), text(1));
            break;
         case "remove_metatile":
            TilesetEdits.remove_metatile(data, text(0));
            break;
         case "set_transparent":
            TilesetEdits.set_transparent(data, text(0), given[1] as string);
            break;
         case "set_place":
            FixedTilesets.set_place(data, (JsonObject)given[0]!);
            break;
         case "set_bank_color":
            FixedTilesets.set_bank_color(data, number(0), number(1), text(2));
            break;
         case "remove_last_bank":
            FixedTilesets.remove_last_bank(data);
            break;
         case "add_fixed_metatile":
            FixedTilesets.add_metatile(data, text(0));
            break;
         case "set_entry":
            FixedTilesets.set_entry(data, text(0), number(1), number(2));
            break;
         case "add_animation":
            TileAnimations.add(data, text(0), text(1), given[2] as string);
            break;
         case "set_animation":
            TileAnimations.set(data, number(0), (JsonObject)given[1]!);
            break;
         case "remove_animation":
            TileAnimations.remove(data, number(0));
            break;
         case "set_targets":
            TileAnimations.set_targets(data, number(0), (given[1] as JsonArray)?.objects().ToList());
            break;
         case "use_targets":
            TileAnimations.use_targets(data, number(0));
            break;
         case "add_target":
            TileAnimations.add_target(data, number(0), given[1], number(2));
            break;
         case "remove_target":
            TileAnimations.remove_target(data, number(0), number(1));
            break;
         default:
            throw new InvalidOperationException($"no edit {name}");
      }
   }

   /// <summary>Removes, adds and renames metatiles of a world's tilesets, saves it and names the maps that
   /// changed.</summary>
   private static JsonArray edit_world(JsonObject request)
   {
      World world = World.open(request.text("path")!);
      JsonArray changed = [];

      foreach (JsonArray edit in request.array("edits")!.OfType<JsonArray>())
      {
         (string tileset, string name) = ((string)edit[1]!, (string)edit[2]!);

         try
         {
            changed.Add(new JsonArray(edit[0] switch
            {
               "rename" => world.rename_metatile(tileset, name, (string)edit[3]!),
               "remove" => world.edit_tileset(tileset, "Delete", d => TilesetEdits.remove_metatile(d.data, name)),
               _ => world.edit_tileset(tileset, "New", d => TilesetEdits.add_metatile(d.data, name)),
            }));
         }
         catch (DocumentError e)
         {
            changed.Add(e.Message);
         }
      }

      changed.Add(WorldDump.keyed(world.tileset_names.ToDictionary(n => n, world.companions),
                                  c => new JsonArray(c)));
      changed.Add(world.check_events());
      changed.Add(world.check_encounters());
      changed.Add(world.validate());
      world.save_all();
      return changed;
   }
}
