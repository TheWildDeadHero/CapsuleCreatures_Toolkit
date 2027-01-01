using Agate.App.Controls;
using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Editing;
using Jade.Core.Worlds;

namespace Agate.App.Maps;

/// <summary>
/// The metatiles of the map's tilesets. A click picks one; a drag picks a rectangle inside one tileset to paint with.
/// </summary>
internal sealed class PaletteView : PaintedView
{
   private MapSession? session;
   private PaletteLayout layout = new([], 0);
   private PalettePosition? anchor;

   /// <summary>Creates the view.</summary>
   public PaletteView(Element parent) : base(parent, WindowStyle.SCROLL_DOWN)
   {
   }

   /// <summary>Raised with the metatile under the mouse, or null.</summary>
   public event Action<string?>? hovered;

   /// <inheritdoc/>
   protected override int scroll_step => PaletteLayout.PICTURE;

   /// <summary>Shows a session's palette, or nothing.</summary>
   public void show(MapSession? shown)
   {
      session = shown;
      lay_out(inner_size.w);
   }

   /// <summary>Draws the picked metatiles' frames again.</summary>
   public void refresh_pick() => invalidate();

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      lay_out(w);
      base.arrange(w, h);
   }

   /// <inheritdoc/>
   protected override IReadOnlyList<PixelLabel> paint(PixelSurface surface)
   {
      MapPainter.draw_palette(surface, session, layout);
      return [];
   }

   /// <inheritdoc/>
   protected override void on_press(int x, int y, bool is_right)
   {
      anchor = layout.position_at(x, y);

      if (anchor is PalettePosition at)
      {
         session?.select_stamp(layout.stamp_between(at, at));
         hold_mouse();
      }
   }

   /// <inheritdoc/>
   protected override void on_move(int x, int y)
   {
      PalettePosition? position = layout.position_at(x, y);
      hovered?.Invoke(position is PalettePosition under ? layout.name_at(under) : null);

      if (anchor is PalettePosition from && position is PalettePosition to &&
          layout.stamp_between(from, to) is Stamp stamp)
      {
         session?.select_stamp(stamp);
      }
   }

   /// <inheritdoc/>
   protected override void on_release() => anchor = null;

   /// <inheritdoc/>
   protected override void on_drag_lost() => anchor = null;

   /// <inheritdoc/>
   protected override void on_leave() => hovered?.Invoke(null);

   private void lay_out(int w)
   {
      layout = new PaletteLayout(session?.palette ?? [], w);

      if (drawing_size.h != layout.height)
      {
         set_drawing(0, layout.height, 0, offset.y);
      }

      invalidate();
   }
}
