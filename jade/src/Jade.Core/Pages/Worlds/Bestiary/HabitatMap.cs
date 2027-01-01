using Jade.Core.Bestiaries;
using Jade.Core.Compilers;
using Jade.Core.Drawing;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>
/// The world's maps as small pictures, those in the chosen entry's habitat tinted. They are drawn a few at a time, so
/// a large world stays usable.
/// </summary>
/// <param name="panel">The panel they are on.</param>
internal sealed class HabitatMap(BestiaryPanel panel)
{
   private const int SIDE = 96;
   private const int FRAME = 4;
   private const int TINT_STRENGTH = 110;
   private const int DIMMED = 89;
   private const int FULL = 255;
   private const int LEGEND_SIDE = 14;
   private const int DRAWN_AT_ONCE = 8;
   private const double DRAW_INTERVAL_MS = 1;
   private static readonly (byte, byte, byte) background = (30, 30, 34);

   private readonly Dictionary<string, PixelImage?> pictures = [];
   private string? drawn_state;
   private IDisposable? timer;

   /// <summary>Stops drawing.</summary>
   public void stop()
   {
      timer?.Dispose();
      timer = null;
   }

   /// <summary>The maps for an entry.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="key">The entry, or null.</param>
   /// <param name="habitat">Its habitat, or null.</param>
   public Column view(Bestiary bestiary, string? key, HabitatView? habitat)
   {
      IReadOnlyDictionary<string, int?> tiers = key is null || habitat is null ? new Dictionary<string, int?>()
                                                                               : bestiary.map_tiers(key);
      List<string> names = Bestiary.names(bestiary.tiers);
      draw_some(bestiary);
      return new Column(
         new Scroll(new Row([.. bestiary.map_names.Select(map => tile(map, tiers, names))]) { key = "maps",
                                                                                             wraps = true })
         {
            weight = 1,
         },
         legend(names, habitat?.is_hidden == true),
         new Label("A map is tinted by the entry's most common tier among the areas it is in; the others are dimmed.",
                   TextStyle.Muted))
      {
         weight = 1,
      };
   }

   private static Column legend(List<string> tiers, bool is_hidden)
   {
      IEnumerable<Node> entry((byte, byte, byte) color, string text)
      {
         return
         [
            new Canvas(LEGEND_SIDE, LEGEND_SIDE, color, () =>
            {
               PixelImage square = new(LEGEND_SIDE, LEGEND_SIDE);
               square.fill(new CellArea(0, 0, LEGEND_SIDE, LEGEND_SIDE), color);
               return square;
            }),
            new Label(text),
         ];
      }

      return new Column(
         is_hidden ? new Label("The habitat is hidden: no map is tinted.") { key = "hidden note" } : null,
         new Row(
         [
            .. tiers.SelectMany((name, i) => entry(BestiaryTiers.color_of(i), name)),
            .. entry(BestiaryTiers.listed_color,
                     tiers.Count > 0 ? "in the habitat, no tier (added)" : "in the habitat"),
         ])
         {
            key = "legend", wraps = true,
         });
   }

   private Column tile(string map, IReadOnlyDictionary<string, int?> tiers, List<string> names)
   {
      bool is_listed = tiers.TryGetValue(map, out int? tier);
      string what = !is_listed ? "not in the habitat"
                  : tier is int i && i < names.Count ? $"tier {names[i]}" : "in the habitat";
      PixelImage? picture = pictures.GetValueOrDefault(map);
      return new Column(new Canvas(SIDE, SIDE, (picture, is_listed, tier), () => paint(picture, is_listed, tier))
                        {
                           key = $"map {map}", tip = $"{map}: {what}",
                        },
                        new Label(map))
      {
         width = SIDE,
      };
   }

   private static PixelImage paint(PixelImage? picture, bool is_listed, int? tier)
   {
      PixelImage image = new(SIDE, SIDE);
      CellArea all = new(0, 0, SIDE, SIDE);
      image.fill(all, background);

      if (picture is not null)
      {
         draw_scaled(image, picture, is_listed ? FULL : DIMMED);
      }

      if (is_listed)
      {
         (byte, byte, byte) color = BestiaryTiers.color_of(tier);
         image.fill(all, color, TINT_STRENGTH);

         for (int i = 0; i < FRAME; i++)
         {
            image.outline(new CellArea(i, i, SIDE - 2 * i, SIDE - 2 * i), color);
         }
      }

      return image;
   }

   /// <summary>Draws a picture as large as fits inside the frame, in the middle.</summary>
   private static void draw_scaled(PixelImage image, PixelImage picture, int strength)
   {
      const int ROOM = SIDE - 2 * FRAME;
      int longest = Math.Max(picture.w, picture.h);
      (int w, int h) = (Math.Max(1, picture.w * ROOM / longest), Math.Max(1, picture.h * ROOM / longest));

      foreach (Cell pixel in new CellArea(0, 0, w, h).cells())
      {
         int from = (pixel.y * picture.h / h * picture.w + pixel.x * picture.w / w) * PixelImage.RGBA_BYTES;
         image.blend((SIDE - w) / 2 + pixel.x, (SIDE - h) / 2 + pixel.y,
                     (picture.rgba[from], picture.rgba[from + PixelImage.GREEN], picture.rgba[from + PixelImage.BLUE]),
                     strength);
      }
   }

   /// <summary>Draws the next maps there is no picture of; a timer goes on with the rest.</summary>
   private void draw_some(Bestiary bestiary)
   {
      if (bestiary.world is not World world)
      {
         return;
      }

      // The bestiary's own changes don't change a map.
      string state = string.Join('|', world.open_documents
         .Where(d => d.revision > 0 && d != bestiary.document && d != bestiary.project)
         .Select(d => $"{d.path}:{d.revision}").Order(StringComparer.Ordinal));

      if (drawn_state != state)
      {
         pictures.Clear();
         drawn_state = state;
      }

      List<string> missing = world.map_names.Where(map => !pictures.ContainsKey(map)).ToList();

      foreach (string map in missing.Take(DRAWN_AT_ONCE))
      {
         pictures[map] = world.compiled_map(map).value is CompiledMap compiled ? MapOverview.draw(compiled) : null;
      }

      stop();

      if (missing.Count > DRAWN_AT_ONCE)
      {
         timer = panel.host.repeat(TimeSpan.FromMilliseconds(DRAW_INTERVAL_MS), () =>
         {
            stop();
            panel.refresh();
         });
      }
   }
}
