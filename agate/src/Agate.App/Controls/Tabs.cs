using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>A row of tabs above a frame. What the chosen one shows lies in front of it, in the same window.</summary>
internal sealed unsafe class TabBar : SystemControl
{
   private IReadOnlyList<string> shown = [];

   /// <summary>Creates the tabs.</summary>
   public TabBar(Element parent) : base(parent, "SysTabControl32", "",
                                        WindowStyle.TAB_STOP | WindowStyle.CLIP_SIBLINGS)
   {
   }

   /// <summary>Raised with the position of the tab the user chose.</summary>
   public event Action<int>? chosen;

   /// <summary>Shows tabs, one of them chosen.</summary>
   public void show(IReadOnlyList<string> labels, int selected)
   {
      if (!shown.SequenceEqual(labels))
      {
         shown = labels;
         send(TabCode.CLEAR);

         for (int i = 0; i < labels.Count; i++)
         {
            fixed (char* start = labels[i])
            {
               TabItem item = new() { mask = TabCode.MASK_TEXT, text = start };
               send(TabCode.INSERT, i, (nint)(&item));
            }
         }
      }

      if (send(TabCode.GET_SELECTION) != selected)
      {
         send(TabCode.SELECT, selected);
      }
   }

   /// <summary>The part of a rectangle that is left for what a tab shows.</summary>
   public PixelRect inside(PixelRect outside)
   {
      Rect rect = new() { left = outside.x, top = outside.y, right = outside.right, bottom = outside.bottom };
      send(TabCode.ADJUST, 0, (nint)(&rect));
      return new PixelRect(rect.left, rect.top, Math.Max(0, rect.right - rect.left),
                           Math.Max(0, rect.bottom - rect.top));
   }

   /// <inheritdoc/>
   public override nint? on_notify(int code, nint details)
   {
      if (code == TabCode.SELECTION_CHANGED)
      {
         chosen?.Invoke((int)send(TabCode.GET_SELECTION));
      }

      return null;
   }
}

/// <summary>Tabs that show one of several windows, which all have the tabs' own parent and were made before.</summary>
internal sealed class TabbedWindows
{
   private readonly TabBar bar;
   private readonly IReadOnlyList<(string label, Window page)> pages;
   private int selected;

   /// <summary>Creates the tabs. The first one is shown.</summary>
   public TabbedWindows(Element parent, params IReadOnlyList<(string label, Window page)> pages)
   {
      this.pages = pages;
      bar = new TabBar(parent);
      bar.chosen += choose;
      choose(0);
   }

   /// <summary>Puts them somewhere in their parent.</summary>
   public void place(PixelRect at)
   {
      bar.place(at);
      PixelRect inside = bar.inside(at);

      foreach ((_, Window page) in pages)
      {
         page.place(inside);
      }
   }

   private void choose(int wanted)
   {
      selected = wanted;
      bar.show(pages.Select(p => p.label).ToList(), selected);

      for (int i = 0; i < pages.Count; i++)
      {
         pages[i].page.show(i == selected);
      }
   }
}
