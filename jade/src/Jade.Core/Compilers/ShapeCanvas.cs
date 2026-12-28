using System.Collections.Frozen;
using Jade.Core.Json;

namespace Jade.Core.Compilers;

/// <summary>
/// An indexed image that a manifest's shapes are drawn into, each over the ones before. A pixel is inside a curved
/// shape when its centre is.
/// </summary>
public sealed class ShapeCanvas(int w, int h)
{
   private const int DEFAULT_STRIPE_PERIOD = 8;
   private const int DEFAULT_CHECKER_CELL = 8;
   private const int DEFAULT_DOT_COUNT = 32;
   private const int MIN_POLYGON_POINTS = 3;
   private const int MIN_PATTERN_COLORS = 2;

   /// <summary>Pixels looked at beyond a curved shape's radius. A radius of 0 fills exactly this box: 3 x 3 pixels.
   /// </summary>
   private const int BOUNDS_MARGIN = 1;

   /// <summary>Coordinates are doubled, so pixel centres (x + 0.5) are whole numbers.</summary>
   private const long SCALE = 2;

   /// <summary>The scale of squared, doubled distances.</summary>
   private const long SCALE_SQUARED = SCALE * SCALE;

   /// <summary>The random numbers of "dots": the engine's generator, so every build draws the same ones.</summary>
   private const uint RANDOM_MULTIPLIER = 747796405;

   /// <summary>Added after each multiplication of the generator.</summary>
   private const uint RANDOM_INCREMENT = 2891336453;

   /// <summary>The generator's low bits are too regular to use.</summary>
   private const int RANDOM_SHIFT = 16;

   private static readonly OrderedDictionary<string, FrozenSet<string>> keys_of = new()
   {
      ["rect"] = keys("x", "y", "w", "h", "color"),
      ["frame"] = keys("x", "y", "w", "h", "color", "width"),
      ["circle"] = keys("cx", "cy", "r", "color"),
      ["ring"] = keys("cx", "cy", "r", "width", "color"),
      ["ellipse"] = keys("cx", "cy", "rx", "ry", "color"),
      ["polygon"] = keys("points", "color"),
      ["vgradient"] = keys("x", "y", "w", "h", "colors"),
      ["hgradient"] = keys("x", "y", "w", "h", "colors"),
      ["stripes"] = keys("x", "y", "w", "h", "colors", "period", "dir"),
      ["checker"] = keys("x", "y", "w", "h", "colors", "cell"),
      ["dots"] = keys("x", "y", "w", "h", "color", "count", "seed", "size"),
   };

   /// <summary>The picture so far.</summary>
   public IndexedImage image { get; } = new(w, h, new byte[w * h]);

   private static FrozenSet<string> keys(params string[] names) => names.Append("shape").ToFrozenSet();

   /// <summary>Draws one shape.</summary>
   /// <param name="value">The shape object.</param>
   /// <param name="color_count">Colors of the palette, for checks.</param>
   /// <param name="where">Location for messages.</param>
   public void draw(object? value, int color_count, string where)
   {
      JsonObject given = value as JsonObject ?? throw new ManifestError($"{where}: expected an object");

      if (given.text("shape") is not string kind || !keys_of.TryGetValue(kind, out FrozenSet<string>? allowed))
      {
         throw new ManifestError($"{where}: unknown shape {JsonText.repr(given.get("shape"))} " +
                                 $"(known: {string.Join(", ", keys_of.Keys)})");
      }

      Manifests.check_keys(given, allowed, where);
      Shape shape = new(given, kind, color_count, where);

      switch (kind)
      {
         case "circle" or "ring" or "ellipse":
            draw_ellipse(shape);
            break;

         case "polygon":
            draw_polygon(shape);
            break;

         default:
            draw_area(shape);
            break;
      }
   }

   private void put(int x, int y, byte color)
   {
      if (x >= 0 && x < image.w && y >= 0 && y < image.h)
      {
         image.indices[y * image.w + x] = color;
      }
   }

   private void draw_area(Shape shape)
   {
      (int x0, int y0) = (shape.number("x", 0), shape.number("y", 0));
      (int width, int height) = (shape.number("w", image.w), shape.number("h", image.h));

      if (shape.kind == "dots")
      {
         draw_dots(shape, x0, y0, width, height);
         return;
      }

      Func<int, int, byte?> color_at = area_colors(shape, width, height);

      // Pixels off the canvas are never drawn, so only the visible part is visited.
      for (int y = Math.Max(0, -y0); y < Math.Min(height, image.h - y0); y++)
      {
         for (int x = Math.Max(0, -x0); x < Math.Min(width, image.w - x0); x++)
         {
            if (color_at(x, y) is byte color)
            {
               put(x0 + x, y0 + y, color);
            }
         }
      }
   }

   /// <summary>What a rectangular shape shows at a position inside it (null: nothing).</summary>
   private static Func<int, int, byte?> area_colors(Shape shape, int width, int height)
   {
      switch (shape.kind)
      {
         case "rect":
            byte fill = shape.color();
            return (_, _) => fill;

         case "frame":
            byte line = shape.color();
            int thick = shape.number("width", 1);
            return (x, y) => x < thick || x >= width - thick || y < thick || y >= height - thick ? line : null;

         case "vgradient":
            byte[] down = shape.colors();
            return (_, y) => down[Math.Min(down.Length - 1, y * down.Length / Math.Max(1, height))];

         case "hgradient":
            byte[] across = shape.colors();
            return (x, _) => across[Math.Min(across.Length - 1, x * across.Length / Math.Max(1, width))];

         case "stripes":
            byte[] stripes = shape.colors();
            int period = Math.Max(1, shape.number("period", DEFAULT_STRIPE_PERIOD));
            bool vertical = shape.is_vertical;
            return (x, y) => stripes[(vertical ? x : y) / period % stripes.Length];

         default:
            byte[] squares = shape.colors();
            int cell = shape.number("cell", DEFAULT_CHECKER_CELL);

            if (cell < 1)
            {
               throw new ManifestError($"{shape.where}: checker.cell must be 1 or more");
            }

            return (x, y) => squares[(x / cell + y / cell) % squares.Length];
      }
   }

   private void draw_dots(Shape shape, int x0, int y0, int width, int height)
   {
      byte color = shape.color();
      int count = shape.number("count", DEFAULT_DOT_COUNT);
      int size = shape.number("size", 1);
      uint state = unchecked((uint)shape.number("seed", 1));

      int random(int range)
      {
         state = unchecked(RANDOM_MULTIPLIER * state + RANDOM_INCREMENT);
         return (int)((state >> RANDOM_SHIFT) % (uint)Math.Max(1, range));
      }

      for (int i = 0; i < count; i++)
      {
         int x = x0 + random(width);
         int y = y0 + random(height);

         for (int dy = 0; dy < size; dy++)
         {
            for (int dx = 0; dx < size; dx++)
            {
               put(x + dx, y + dy, color);
            }
         }
      }
   }

   private void draw_ellipse(Shape shape)
   {
      bool round = shape.kind != "ellipse";
      (int cx, int cy) = (shape.number("cx"), shape.number("cy"));
      int rx = shape.number(round ? "r" : "rx");
      int ry = shape.number(round ? "r" : "ry");
      (long rx2, long ry2) = ((long)rx * rx, (long)ry * ry);

      // A ring leaves out the circle inside its width.
      long hole = shape.kind == "ring" ? Math.Max(0, rx - shape.number("width")) : 0;
      byte color = shape.color();

      for (int y = Math.Max(0, cy - ry - BOUNDS_MARGIN); y <= Math.Min(image.h - 1, cy + ry + BOUNDS_MARGIN); y++)
      {
         for (int x = Math.Max(0, cx - rx - BOUNDS_MARGIN); x <= Math.Min(image.w - 1, cx + rx + BOUNDS_MARGIN); x++)
         {
            long dx = SCALE * (x - cx) + 1;
            long dy = SCALE * (y - cy) + 1;

            // (dx / 2rx)^2 + (dy / 2ry)^2 <= 1, multiplied out to stay in whole numbers.
            bool inside = dx * dx * ry2 + dy * dy * rx2 <= SCALE_SQUARED * rx2 * ry2;
            bool in_hole = hole > 0 && dx * dx + dy * dy < SCALE_SQUARED * hole * hole;

            if (inside && !in_hole)
            {
               put(x, y, color);
            }
         }
      }
   }

   private void draw_polygon(Shape shape)
   {
      List<(long x, long y)> points = shape.points(MIN_POLYGON_POINTS);
      byte color = shape.color();

      for (int y = 0; y < image.h; y++)
      {
         for (int x = 0; x < image.w; x++)
         {
            (long px, long py) = (SCALE * x + 1, SCALE * y + 1);
            bool inside = false;
            (long x, long y) previous = points[^1];

            // Even-odd rule: count the edges a ray to the right of the centre crosses.
            foreach ((long x, long y) point in points)
            {
               (long ax, long ay) = (SCALE * point.x, SCALE * point.y);
               (long bx, long by) = (SCALE * previous.x, SCALE * previous.y);
               previous = point;

               if (ay > py != by > py &&
                   (px - ax) * (by - ay) < (bx - ax) * (py - ay) == by > ay)
               {
                  inside = !inside;
               }
            }

            if (inside)
            {
               put(x, y, color);
            }
         }
      }
   }

   /// <summary>A shape object's fields, checked.</summary>
   private sealed class Shape(JsonObject given, string kind, int color_count, string where)
   {
      public string kind { get; } = kind;

      public string where { get; } = where;

      public bool is_vertical => given.text("dir") == "v";

      public int number(string key, int? missing = null)
      {
         object? value = given.get(key, missing is int fallback ? (long)fallback : null);
         return value is long found && found is >= int.MinValue and <= int.MaxValue
            ? (int)found
            : throw new ManifestError($"{where}: {kind}.{key} must be an integer, got {JsonText.repr(value)}");
      }

      public byte color() => check_color(given.get("color"));

      public byte[] colors()
      {
         return given.array("colors") is { Count: >= MIN_PATTERN_COLORS } listed
            ? listed.Select(check_color).ToArray()
            : throw new ManifestError(
               $"{where}: {kind}.colors needs at least {MIN_PATTERN_COLORS} color indices");
      }

      public List<(long x, long y)> points(int fewest)
      {
         if (given.array("points") is not JsonArray listed || listed.Count < fewest)
         {
            throw new ManifestError($"{where}: polygon needs at least {fewest} points");
         }

         return listed.Select(p => p is JsonArray and [long x, long y, ..]
                                 ? (x, y)
                                 : throw new ManifestError($"{where}: polygon points are [x, y]")).ToList();
      }

      private byte check_color(object? value)
      {
         return value is long index && index >= 0 && index <= color_count
            ? (byte)index
            : throw new ManifestError(
               $"{where}: color must be 0 (transparent) or 1-{color_count}, got {JsonText.repr(value)}");
      }
   }
}
