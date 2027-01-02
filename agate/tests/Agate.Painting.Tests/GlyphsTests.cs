using Jade.Core.Compilers;
using Xunit;

namespace Agate.Painting.Tests;

public sealed class GlyphsTests
{
   [Fact]
   public void every_glyph_has_a_picture()
   {
      foreach (Glyph glyph in Enum.GetValues<Glyph>())
      {
         PixelImage picture = Glyphs.of(glyph);
         Assert.Equal((Glyphs.SIZE, Glyphs.SIZE), (picture.w, picture.h));
         Assert.Contains(picture.rgba, channel => channel != 0);
         Assert.Same(picture, Glyphs.of(glyph));
      }
   }
}
