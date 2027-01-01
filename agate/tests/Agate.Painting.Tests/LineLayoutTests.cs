using Xunit;

namespace Agate.Painting.Tests;

public sealed class LineLayoutTests
{
   private const int SPACING = 6;

   [Fact]
   public void the_free_space_goes_to_those_with_a_weight()
   {
      Assert.Equal([50, 88, 150], LineLayout.share([(50, 0), (10, 1), (150, 0)], 300, SPACING));
      Assert.Equal([98, 196], LineLayout.share([(0, 1), (0, 2)], 300, SPACING));
   }

   [Fact]
   public void no_pixel_is_lost_to_rounding()
   {
      Assert.Equal(100, LineLayout.share([(0, 1), (0, 1), (0, 1)], 100, 0).Sum());
   }

   [Fact]
   public void fixed_ones_give_way_where_there_is_too_little_room()
   {
      int[] lengths = LineLayout.share([(200, 0), (0, 1), (100, 0)], 100, 0);
      Assert.Equal([40, 40, 20], lengths);
   }

   [Fact]
   public void those_with_their_own_length_leave_the_others_what_they_need()
   {
      const int LEAST = 60;
      Assert.Equal([26, 61, 13], LineLayout.share([(200, 0), (0, 1), (100, 0)], 100, 0, LEAST));
   }

   [Fact]
   public void without_a_weight_each_keeps_its_length()
   {
      Assert.Equal([30, 40], LineLayout.share([(30, 0), (40, 0)], 300, SPACING));
      Assert.Empty(LineLayout.share([], 300, SPACING));
   }

   [Fact]
   public void a_row_breaks_where_the_next_entry_does_not_fit()
   {
      List<List<int>> lines = LineLayout.wrap([40, 40, 40, 200, 10], 100, SPACING);
      Assert.Equal([[0, 1], [2], [3], [4]], lines);
   }
}
