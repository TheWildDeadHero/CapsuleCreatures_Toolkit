using Jade.Core.Compilers;

namespace Jade.Core.Assets.Animation;

/// <summary>Draws a simple sprite the way the console scales and turns it.</summary>
public static class AffinePicture
{
   /// <summary>The sprites offered.</summary>
   public static readonly IReadOnlyList<string> SHAPES = [BALL, "box"];

   private const string BALL = "ball";
   private const int BALL_SIDE = 32;
   private const int BOX_SIDE = 16;
   private const int BALL_RADIUS = 15;
   private const int RING_RADIUS = 9;
   private const int MARKER_ROWS = 6;
   private const int MARKER_HALF_WIDTH = 3;
   private const int FRACTION_BITS = 8;
   private const int HALF = 2;

   private static readonly (byte, byte, byte) body = (224, 64, 48);
   private static readonly (byte, byte, byte) ring = (112, 32, 24);
   private static readonly (byte, byte, byte) marker = (255, 255, 255);
   private static readonly (byte, byte, byte) edge = (248, 248, 0);

   /// <summary>The sprite drawn with a matrix.</summary>
   /// <param name="matrix">The matrix.</param>
   /// <param name="shape">One of <see cref="SHAPES"/>.</param>
   /// <param name="is_double">Whether its area is twice as large, so nothing is cut off.</param>
   public static PixelImage draw(AffineMatrix matrix, string shape = BALL, bool is_double = true)
   {
      int side = shape == BALL ? BALL_SIDE : BOX_SIDE;
      int area = is_double ? side + side : side;
      PixelImage image = new(area, area);

      for (int i = 0; i < image.count; i++)
      {
         (int dx, int dy) = (i % area - area / HALF, i / area - area / HALF);
         int x = ((matrix.pa * dx + matrix.pb * dy) >> FRACTION_BITS) + side / HALF;
         int y = ((matrix.pc * dx + matrix.pd * dy) >> FRACTION_BITS) + side / HALF;

         if (x >= 0 && x < side && y >= 0 && y < side &&
             (shape == BALL ? ball(x, y) : box(x, y)) is (byte, byte, byte) color)
         {
            image.set(i, color);
         }
      }

      return image;
   }

   private static (byte, byte, byte) box(int x, int y)
   {
      return x is 0 or BOX_SIDE - 1 || y is 0 or BOX_SIDE - 1 ? edge : x < BOX_SIDE / HALF ? body : ring;
   }

   private static (byte, byte, byte)? ball(int x, int y)
   {
      (int dx, int dy) = (x - BALL_SIDE / HALF, y - BALL_SIDE / HALF);
      int distance = dx * dx + dy * dy;
      return distance >= BALL_RADIUS * BALL_RADIUS ? null
         : y <= MARKER_ROWS && Math.Abs(dx) <= MARKER_HALF_WIDTH ? marker
         : distance > RING_RADIUS * RING_RADIUS ? ring : body;
   }
}
