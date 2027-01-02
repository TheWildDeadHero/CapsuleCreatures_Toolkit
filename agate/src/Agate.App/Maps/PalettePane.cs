using Agate.App.Controls;
using Agate.Painting;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Agate.App.Maps;

/// <summary>The tilesets of the map and their metatiles, from which the user picks what is painted.</summary>
internal sealed class PalettePane : Window
{
   private const int TILESETS_WIDTH = 78;

   private readonly Button choose;
   private readonly Label tilesets;
   private readonly PaletteView palette;
   private readonly Label palette_name;
   private MapSession? session;

   /// <summary>Creates the pane.</summary>
   public PalettePane(Element parent, Tips tips) : base(parent)
   {
      choose = new Button(this, "Tilesets...", choose_tilesets);
      tilesets = new Label(this);
      palette = new PaletteView(this);
      palette_name = new Label(this);
      tips.add(choose, "Choose the tilesets this map draws from");
      palette.hovered += show_name;
   }

   /// <summary>Shows a session, or nothing.</summary>
   public void show(MapSession? shown)
   {
      session = shown;
      palette.show(session);
      List<string> uses = session?.palette.Select(section => section.tileset).ToList() ?? [];
      tilesets.text = session?.map is null ? "" : uses.Count > 0 ? string.Join(", ", uses) : "none yet";

      // Another map may draw from other tilesets.
      show_name(null);
   }

   /// <summary>Shows what is painted next.</summary>
   public void show_pick()
   {
      palette.refresh_pick();
      show_name(null);
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      PixelRect space = new(0, 0, w, h);
      PixelRect row = Metrics.take_top(ref space);
      choose.place(Metrics.take_left(ref row, TILESETS_WIDTH));
      tilesets.place(row with { y = row.y + Metrics.TEXT_DROP, h = Metrics.LINE });
      palette_name.place(Metrics.take_bottom(ref space, Metrics.LINE));
      palette.place(space);
   }

   /// <summary>Names the metatile under the mouse, or what is picked.</summary>
   private void show_name(string? hovered)
   {
      palette_name.text = hovered ?? session?.stamp switch
      {
         null => "",
         { is_single: true } one => one[0, 0] ?? "",
         Stamp several => $"{several.w} x {several.h} metatiles",
      };
   }

   private void choose_tilesets()
   {
      if (session?.map is not JsonObject map)
      {
         return;
      }

      IReadOnlyList<string> offered = session.world.tileset_names;

      if (offered.Count == 0)
      {
         Dialogs.tell("Tilesets", "This world has no tilesets yet.");
      }
      else if (Dialogs.ask_names("Tilesets", $"Tilesets {session.map_name} draws from:", offered,
                                 session.world.tilesets_of(map)) is List<string> chosen)
      {
         session.set_tilesets(chosen);
      }
   }
}
