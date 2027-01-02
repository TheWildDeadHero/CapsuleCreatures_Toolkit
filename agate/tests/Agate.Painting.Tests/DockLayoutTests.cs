using Xunit;

namespace Agate.Painting.Tests;

public sealed class DockLayoutTests
{
   private const int SPACING = 6;

   [Fact]
   public void without_panes_the_middle_gets_everything()
   {
      DockLayout layout = DockLayout.of(800, 600, [], SPACING);
      Assert.Equal(new PixelRect(0, 0, 800, 600), layout.main);
      Assert.Empty(layout.boundaries);
   }

   [Fact]
   public void panes_stand_around_the_middle_in_their_order()
   {
      DockLayout layout = DockLayout.of(1000, 600,
      [
         new DockPane(DockSide.Left, 100), new DockPane(DockSide.Left, 150), new DockPane(DockSide.Right, 80),
         new DockPane(DockSide.Right, 120), new DockPane(DockSide.Bottom, 94),
      ], SPACING);
      Assert.Equal(new PixelRect(0, 0, 100, 500), layout.panes[0]);
      Assert.Equal(new PixelRect(106, 0, 150, 500), layout.panes[1]);
      Assert.Equal(new PixelRect(794, 0, 80, 500), layout.panes[2]);
      Assert.Equal(new PixelRect(880, 0, 120, 500), layout.panes[3]);
      Assert.Equal(new PixelRect(0, 506, 1000, 94), layout.panes[4]);
      Assert.Equal(new PixelRect(262, 0, 526, 500), layout.main);
   }

   [Fact]
   public void panes_give_way_where_the_window_is_narrow()
   {
      DockLayout layout = DockLayout.of(500, 600, [new DockPane(DockSide.Left, 400), new DockPane(DockSide.Right, 200)],
                                        SPACING);
      Assert.Equal([200, 100], layout.panes.Select(pane => pane.w));
      Assert.Equal(188, layout.main.w);
   }

   [Fact]
   public void panes_below_each_other_share_a_column()
   {
      DockLayout layout = DockLayout.of(1000, 600,
      [
         new DockPane(DockSide.Right, 200, height: 250), new DockPane(DockSide.Right, 300, true),
      ], SPACING);
      Assert.Equal(new PixelRect(800, 0, 200, 250), layout.panes[0]);
      Assert.Equal(new PixelRect(800, 256, 200, 344), layout.panes[1]);
      DockBoundary between = Assert.Single(layout.boundaries, boundary => boundary.is_height);
      Assert.Equal((new PixelRect(800, 250, 200, SPACING), 0, 1), (between.place, between.pane, between.direction));
   }

   [Fact]
   public void a_pane_below_a_closed_one_has_the_column_alone()
   {
      DockLayout layout = DockLayout.of(1000, 600, [new DockPane(DockSide.Right, 300, true)], SPACING);
      Assert.Equal(new PixelRect(700, 0, 300, 600), layout.panes[0]);
   }

   [Fact]
   public void every_boundary_lies_between_what_it_divides()
   {
      DockLayout layout = DockLayout.of(1000, 600,
      [
         new DockPane(DockSide.Left, 100), new DockPane(DockSide.Right, 200), new DockPane(DockSide.Bottom, 94),
      ], SPACING);
      List<PixelRect> all = [.. layout.panes, layout.main];

      foreach (DockBoundary boundary in layout.boundaries)
      {
         Assert.All(all, place => Assert.True(place.cut_to(boundary.place).is_empty));
      }
   }
}
