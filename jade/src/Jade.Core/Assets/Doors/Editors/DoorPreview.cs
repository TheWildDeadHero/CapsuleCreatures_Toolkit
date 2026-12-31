using System.Diagnostics;
using System.Text.Json;
using Jade.Core.Assets.Sprites;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Assets.Doors.Editors;

/// <summary>Shows a door's frames on a map of a world, or alone, and plays its steps.</summary>
/// <param name="page">The page it is on.</param>
public sealed class DoorPreview(AssetsPage page) : Panel
{
   private const string ALONE = "(the door alone)";
   private const int ZOOM = 4;
   private const int TICK_MS = 16;

   private readonly Stopwatch clock = new();
   private string? key;
   private CompiledDoor? door;
   private World? world;
   private string? world_path;
   private string? picked_path;
   private string? manifest_path;
   private bool is_alone;
   private string? map;
   private Cell anchor;
   private string where = "";
   private (string? key, string? world) located;
   private int? frame;
   private bool is_last_frame = true;
   private IReadOnlyList<object?> timeline = [];
   private int? played;
   private IDisposable? timer;

   /// <inheritdoc/>
   public override string id => "door_preview";

   /// <inheritdoc/>
   public override string title => "Preview";

   /// <summary>Shows another door, or the same one after a change.</summary>
   internal void show(string? shown_key, CompiledDoor? compiled) => (key, door) = (shown_key, compiled);

   /// <summary>Goes back to the last frame, for another door.</summary>
   internal void forget_frame()
   {
      stop_playing();
      is_last_frame = true;
   }

   /// <summary>Plays steps once, at the speed of the handheld's screen.</summary>
   /// <param name="frames">The frame of each display frame.</param>
   internal void play(IReadOnlyList<object?> frames)
   {
      stop_playing();
      timeline = frames;
      clock.Restart();
      timer = host.repeat(TimeSpan.FromMilliseconds(TICK_MS), tick);
      tick();
   }

   /// <summary>Stops, and lets go of the world.</summary>
   public override void stop()
   {
      stop_playing();
      world?.close();
      (world, world_path) = (null, null);
   }

   /// <inheritdoc/>
   public override Node view()
   {
      if (key is null || page.session is null)
      {
         return new Column();
      }

      List<string> worlds = worlds_offered(page.session.manifest.path);
      open_world(is_alone ? null : worlds.Contains(picked_path!) ? picked_path : worlds.FirstOrDefault());
      locate();
      return new Column(
         new Row(new Choice("World", [ALONE, .. worlds.Select(name_of)],
                            world_path is null ? 0 : worlds.IndexOf(world_path) + 1,
                            i => pick_world(i == 0 ? null : worlds[i - 1])),
                 new Button("...", () => attempt(browse)) { key = "browse", tip = "Preview on another world's map" }),
         world is null ? null : Choice.of("Map", world.map_names, map, pick_map),
         world is null
            ? null
            : new Row(place("Anchor cell", "x", anchor.x, x => anchor with { x = x }),
                      place(null, "y", anchor.y, y => anchor with { y = y }),
                      new Button("Bound cell", () => find_cell(false))
                      {
                         tip = "The map's first cell bound to this door (a warp's door, or a bound metatile)",
                      }) { wraps = true },
         frame_choice(),
         picture(),
         new Label(where, TextStyle.Muted) { key = "where" });
   }

   // -- the frame -------------------------------------------------------------------------------------------------

   private Choice? frame_choice()
   {
      if (door is null)
      {
         return null;
      }

      frame = is_last_frame ? door.frames - 1 : frame < door.frames ? frame : door.frames - 1;
      return new Choice("Frame", [DoorCompiler.CLOSED_WORD, .. Enumerable.Range(0, door.frames).Select(f => $"{f}")],
                        frame is int shown ? shown + 1 : 0, i =>
      {
         stop_playing();
         (frame, is_last_frame) = (i == 0 ? null : i - 1, false);
         refresh();
      });
   }

   private Canvas? picture()
   {
      if (door is null)
      {
         return null;
      }

      int? shown = timeline.Count > 0 ? played : frame;
      PixelImage image = (world is null || map is null ? null : DoorPicture.on_map(world, map, anchor, door, shown)) ??
                         DoorPicture.alone(door, shown);
      return new Canvas(image.w, image.h, image, () => image) { key = "picture", zoom = ZOOM };
   }

   private void tick()
   {
      if (timeline.Count == 0)
      {
         stop_playing();
         return;
      }

      long at = SpriteSteps.ms_to_frames(clock.ElapsedMilliseconds);

      if (at >= timeline.Count)
      {
         timer?.Dispose();
         timer = null;
      }

      int? now = (int?)(timeline[(int)Math.Min(at, timeline.Count - 1)] as long?);

      if (now != played || at == 0)
      {
         played = now;
         refresh();
      }
   }

   private void stop_playing()
   {
      timer?.Dispose();
      (timer, timeline) = (null, []);
   }

   // -- the place ------------------------------------------------------------------------------------------------

   private static string name_of(string path) =>
      $"{Path.GetFileName(Path.GetDirectoryName(path))}/{Path.GetFileName(path)}";

   private List<string> worlds_offered(string manifest)
   {
      if (manifest_path != manifest)
      {
         (manifest_path, picked_path, is_alone) = (manifest, null, false);
      }

      List<string> near = DoorSounds.worlds_near(manifest);
      return picked_path is null || near.Contains(picked_path) ? near : [.. near, picked_path];
   }

   private void open_world(string? path)
   {
      if (path == world_path)
      {
         return;
      }

      world?.close();
      (world, world_path) = (null, null);

      try
      {
         world = path is null ? null : World.open(path, page.workspace);
         world_path = path;
      }
      catch (Exception e) when (e is DocumentError or ManifestError or IOException or UnauthorizedAccessException
                                     or JsonException)
      {
         where = $"cannot open {path}: {e.Message}";
      }

      map = world is not null && map is not null && world.map_names.Contains(map) ? map
         : world?.map_names.FirstOrDefault();
   }

   /// <summary>Looks for a cell with the door, once per door and world.</summary>
   private void locate()
   {
      if (world is null || key is null || located == (key, world_path))
      {
         return;
      }

      located = (key, world_path);

      if (WorldDoors.find(world, key, map) is (string found, DoorCell cell))
      {
         (map, anchor) = (found, cell.cell);
         where = text_of(cell);
      }
      else
      {
         where = $"No map of this world binds {key} (World > Doors and draw order, or the door of a warp): pick a " +
                 $"map and " +
                 "a cell";
      }
   }

   private string text_of(DoorCell cell) => $"{map} {cell.cell.x},{cell.cell.y}: {cell.how}";

   private NumberField place(string? label, string axis, int value, Func<int, Cell> moved)
   {
      return new NumberField(label, value, Compilers.Overworld.Rules.MIN_CELL, Compilers.Overworld.Rules.MAX_CELL, n =>
      {
         anchor = moved((int)n);
         refresh();
      }) { key = axis };
   }

   private void pick_world(string? path)
   {
      (picked_path, is_alone, where) = (path, path is null, "");
      refresh();
   }

   private void pick_map(string name)
   {
      map = name;
      find_cell(true);
   }

   private void find_cell(bool is_quiet)
   {
      if (world is not null && key is not null && map is not null)
      {
         if (WorldDoors.cells(world, map, key) is [DoorCell cell, ..])
         {
            anchor = cell.cell;
            where = text_of(cell);
         }
         else if (!is_quiet)
         {
            say($"No cell of {map} is bound to {key}");
         }
      }

      refresh();
   }

   private async Task browse()
   {
      if (await host.open_file(new FileQuestion("Preview on a world", ".json")) is string path)
      {
         pick_world(Documents.PathText.real(path));
      }
   }
}
