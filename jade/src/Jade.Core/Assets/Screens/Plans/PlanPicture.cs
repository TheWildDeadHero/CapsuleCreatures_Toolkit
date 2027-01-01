using System.Buffers.Binary;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;

namespace Jade.Core.Assets.Screens.Plans;

/// <summary>Draws a screen as its plan sets it up.</summary>
public sealed class PlanPicture
{
   private const int WIDTH = ScreenPicture.WIDTH;
   private const int HEIGHT = ScreenPicture.HEIGHT;
   private const int OAM_LINES = 256;
   private const short NOTHING = -1;

   private static readonly (byte r, byte g, byte b) guide_color = (255, 224, 0);

   private readonly ScreenPlan plan;
   private readonly PlanMemory memory;

   private PlanPicture(ScreenPlan plan, Document manifest, bool is_later)
   {
      this.plan = plan;
      memory = new PlanMemory(plan, new PlanAssets(manifest), is_later);
   }

   /// <summary>The screen.</summary>
   /// <param name="plan">The plan.</param>
   /// <param name="manifest">Its assets.</param>
   /// <param name="is_later">Whether the layers the screen applies later are drawn.</param>
   /// <param name="fade">A fade's state, or null.</param>
   /// <param name="has_guides">Whether windows and sprites are outlined.</param>
   public static PixelImage draw(ScreenPlan plan, Document manifest, bool is_later = false, FadeState? fade = null,
                                 bool has_guides = false)
   {
      PlanPicture picture = new(plan, manifest, is_later);
      PixelImage image = picture.compose(fade);

      if (has_guides)
      {
         picture.draw_guides(image);
      }

      return image;
   }

   /// <summary>The colors of 16 banks with a fade's part of its color.</summary>
   private static (byte r, byte g, byte b)[] faded(int[] colors, FadeState? fade, bool is_sprites)
   {
      return colors.Select((color, i) =>
      {
         int bank = i / ScreenColors.BANK_SIZE + (is_sprites ? MapEntry.BANKS : 0);
         bool is_fading = fade is not null && (fade.mask >> bank & 1) != 0;
         return Color5.from_bgr555(!is_fading ? color
            : PlanFade.blend(color, fade!.color, is_sprites ? fade.sprites : fade.background,
                             fade.rounding)).expanded();
      }).ToArray();
   }

   private PixelImage compose(FadeState? fade)
   {
      byte[] tiles = memory.backgrounds();
      IReadOnlyList<int> existing = ScreenPlan.layers_of(plan.mode);
      List<(int priority, short[] pixels)> layers = memory.layers.Values
         .Where(l => l.is_shown && existing.Contains(l.bg)).OrderBy(l => l.priority)
         .Select(l => (l.priority, draw_layer(tiles, l))).ToList();
      short[][] sprites = draw_sprites();
      (int[] backgrounds, int[] objects) = memory.palettes();
      (byte, byte, byte)[] background_colors = faded(backgrounds, fade, false);
      (byte, byte, byte)[] sprite_colors = faded(objects, fade, true);
      PixelImage image = new(WIDTH, HEIGHT);

      for (int i = 0; i < image.count; i++)
      {
         (byte, byte, byte) color = background_colors[0];

         for (int priority = 0; priority < PlanMemory.PRIORITIES; priority++)
         {
            if (sprites[priority][i] >= 0)
            {
               color = sprite_colors[sprites[priority][i]];
               break;
            }

            short[]? hit = layers.FirstOrDefault(l => l.priority == priority && l.pixels[i] >= 0).pixels;

            if (hit is not null)
            {
               color = background_colors[hit[i]];
               break;
            }
         }

         image.set(i, color);
      }

      return image;
   }

   private static short[] empty()
   {
      short[] pixels = new short[WIDTH * HEIGHT];
      Array.Fill(pixels, NOTHING);
      return pixels;
   }

   /// <summary>A layer's colors, by their place in the palette.</summary>
   private static short[] draw_layer(byte[] tiles, PlanLayer layer)
   {
      short[] pixels = empty();
      (int scroll_x, int scroll_y) = layer.is_affine ? (0, 0) : layer.scroll;
      (int offset_x, int offset_y) = (PlanLayer.wrapped(scroll_x, Tile.SIZE), PlanLayer.wrapped(scroll_y, Tile.SIZE));
      (int first_x, int first_y) = ((scroll_x - offset_x) / Tile.SIZE, (scroll_y - offset_y) / Tile.SIZE);

      for (int y = 0; y <= HEIGHT / Tile.SIZE; y++)
      {
         for (int x = 0; x <= WIDTH / Tile.SIZE; x++)
         {
            // A layer that turns ends at its edges; the others repeat.
            if (layer.is_affine && (x >= layer.cells.w || y >= layer.cells.h))
            {
               continue;
            }

            MapEntry entry = entry_at(tiles, layer, layer.cell_at(first_x + x, first_y + y));
            int start = layer.char_block * PlanMemory.CHAR_BLOCK_BYTES + entry.tile * layer.tile_bytes;

            if (start + layer.tile_bytes <= tiles.Length)
            {
               put_tile(pixels, x * Tile.SIZE - offset_x, y * Tile.SIZE - offset_y,
                        ScreenTiles.decode(tiles.AsSpan(start, layer.tile_bytes), layer.bpp),
                        layer.is_8bpp ? 0 : entry.bank, entry);
            }
         }
      }

      return pixels;
   }

   private static MapEntry entry_at(byte[] memory, PlanLayer layer, int cell)
   {
      int at = layer.screen_block * (PlanMemory.BYTES / PlanMemory.SCREEN_BLOCKS) +
               cell * (layer.is_affine ? 1 : PlanMemory.ENTRY_BYTES);
      return layer.is_affine ? new MapEntry(at < memory.Length ? memory[at] : 0)
         : MapEntry.of(at + 1 < memory.Length ? BinaryPrimitives.ReadUInt16LittleEndian(memory.AsSpan(at)) : 0);
   }

   private static void put_tile(short[] pixels, int x, int y, byte[] tile, int bank, MapEntry flips)
   {
      for (int i = 0; i < Tile.PIXELS; i++)
      {
         (int down, int across) = Math.DivRem(i, Tile.SIZE);
         int color = tile[i ^ (flips.is_flipped_h ? Tile.SIZE - 1 : 0) ^ (flips.is_flipped_v ? Tile.PIXELS - Tile.SIZE
                                                                          : 0)];
         (int px, int py) = (x + across, y + down);

         if (color != 0 && px >= 0 && px < WIDTH && py >= 0 && py < HEIGHT)
         {
            pixels[py * WIDTH + px] = (short)(bank * ScreenColors.BANK_SIZE + color);
         }
      }
   }

   /// <summary>The sprites' colors for each priority.</summary>
   private short[][] draw_sprites()
   {
      short[][] layers = Enumerable.Range(0, PlanMemory.PRIORITIES).Select(_ => empty()).ToArray();
      List<SheetPlace> places = memory.sheets();
      byte[] tiles = memory.sprite_tiles(places);
      OrderedDictionary<int, int> banks = memory.sprite_banks();

      // The one in front is drawn last.
      foreach (PlanSprite sprite in plan.sprites.OrderBy(s =>
         (s.priority, s.subpriority)).ThenByDescending(line_of).Reverse())
      {
         if (!sprite.is_window && places.FirstOrDefault(p => p.start >= 0 && p.tag == sprite.sheet) is SheetPlace place)
         {
            draw_sprite(layers[Math.Clamp(sprite.priority, 0, PlanMemory.PRIORITIES - 1)], sprite, tiles, place.start,
                        banks.TryGetValue(sprite.palette_tag, out int bank) ? bank : 0);
         }
      }

      return layers;
   }

   /// <summary>The screen line a sprite's box starts at: among equals the lower one is in front.</summary>
   private static int line_of(PlanSprite sprite)
   {
      int line = PlanLayer.wrapped(sprite.y - sprite.box.h / 2, OAM_LINES);
      return line >= HEIGHT ? line - OAM_LINES : line;
   }

   private static void draw_sprite(short[] pixels, PlanSprite sprite, byte[] tiles, int first_tile, int bank)
   {
      const int BYTES = ScreenAssetCompiler.TILE_BYTES_4BPP;
      (int w, int h) = sprite.pixels;
      (int across, int down) = (w / Tile.SIZE, h / Tile.SIZE);
      MapEntry flips = sprite.flips;

      for (int i = 0; i < across * down; i++)
      {
         int number = first_tile + sprite.frame + i;

         if (number < 0 || number >= PlanMemory.SPRITE_TILES)
         {
            continue;
         }

         (int row, int column) = Math.DivRem(i, across);
         (row, column) = (flips.is_flipped_v ? down - 1 - row : row, flips.is_flipped_h ? across - 1 - column : column);
         put_tile(pixels, sprite.x - w / 2 + column * Tile.SIZE, sprite.y - h / 2 + row * Tile.SIZE,
                  ScreenTiles.decode(tiles.AsSpan(number * BYTES, BYTES), ScreenTiles.BPP_4), bank, flips);
      }
   }

   private void draw_guides(PixelImage image)
   {
      foreach (PlanWindow window in plan.windows)
      {
         (int x, int y) = memory.layers.TryGetValue(window.bg, out PlanLayer? layer) ? layer.scroll : (0, 0);
         outline(image, window.x * Tile.SIZE - x, window.y * Tile.SIZE - y, window.w * Tile.SIZE, window.h * Tile.SIZE);
      }

      foreach (PlanSprite sprite in plan.sprites)
      {
         (int w, int h) = sprite.box;
         outline(image, sprite.x - w / 2, sprite.y - h / 2, w, h);
      }
   }

   private static void outline(PixelImage image, int x, int y, int w, int h)
   {
      for (int i = 0; i < Math.Max(w, h); i++)
      {
         if (i < w)
         {
            put(image, x + i, y);
            put(image, x + i, y + h - 1);
         }

         if (i < h)
         {
            put(image, x, y + i);
            put(image, x + w - 1, y + i);
         }
      }
   }

   private static void put(PixelImage image, int x, int y)
   {
      if (x >= 0 && x < image.w && y >= 0 && y < image.h)
      {
         image.set(y * image.w + x, guide_color);
      }
   }
}
