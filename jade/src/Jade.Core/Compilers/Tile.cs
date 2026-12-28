namespace Jade.Core.Compilers;

/// <summary>One 8 x 8 tile of palette indices. Tiles with the same pixels are equal.</summary>
public sealed class Tile : IEquatable<Tile>
{
   /// <summary>Pixels per side.</summary>
   public const int SIZE = 8;

   /// <summary>Pixels of a tile.</summary>
   public const int PIXELS = SIZE * SIZE;

   /// <summary>Map entry bit: drawn flipped left to right.</summary>
   public const int FLIP_H = 0x400;

   /// <summary>Map entry bit: drawn flipped top to bottom.</summary>
   public const int FLIP_V = 0x800;

   /// <summary>Position in a row or column counted from the other end: position ^ FAR.</summary>
   private const int FAR = SIZE - 1;

   /// <summary>The empty tile.</summary>
   public static readonly Tile BLANK = new(new byte[PIXELS]);

   private readonly byte[] pixels;
   private readonly int hash;

   /// <summary>Wraps 64 indices, rows first.</summary>
   public Tile(byte[] pixels)
   {
      this.pixels = pixels;
      HashCode code = new();
      code.AddBytes(pixels);
      hash = code.ToHashCode();
   }

   /// <summary>The tile's orientations: unflipped, flipped across, down, and both, with their entry bits.</summary>
   public IEnumerable<(int flips, Tile tile)> orientations()
   {
      yield return (0, this);
      yield return (FLIP_H, flipped(FLIP_H));
      yield return (FLIP_V, flipped(FLIP_V));
      yield return (FLIP_H | FLIP_V, flipped(FLIP_H | FLIP_V));
   }

   /// <summary>The palette index a pixel shows when the tile is drawn with some flip bits.</summary>
   public byte pixel(int x, int y, int flips)
   {
      int column = (flips & FLIP_H) != 0 ? x ^ FAR : x;
      int row = (flips & FLIP_V) != 0 ? y ^ FAR : y;
      return pixels[row * SIZE + column];
   }

   /// <inheritdoc/>
   public bool Equals(Tile? other) => other is not null && hash == other.hash && pixels.AsSpan().SequenceEqual(
      other.pixels);

   /// <inheritdoc/>
   public override bool Equals(object? other) => Equals(other as Tile);

   /// <inheritdoc/>
   public override int GetHashCode() => hash;

   private Tile flipped(int flips)
   {
      byte[] turned = new byte[PIXELS];

      for (int i = 0; i < PIXELS; i++)
      {
         turned[i] = pixel(i % SIZE, i / SIZE, flips);
      }

      return new Tile(turned);
   }
}
