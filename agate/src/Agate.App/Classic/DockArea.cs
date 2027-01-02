using Agate.App.Controls;
using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Panels;

namespace Agate.App.Classic;

/// <summary>A pane beside what is in the middle of a <see cref="DockArea"/>.</summary>
/// <param name="id">Its name, the same whatever it shows.</param>
/// <param name="title">What the user reads.</param>
/// <param name="pane">Where it stands, and its size before the user changes it.</param>
/// <param name="content">What it shows, created with its card as the parent.</param>
internal sealed record DockPart(string id, string title, DockPane pane, Element content)
{
   /// <summary>Closes it, where the user's settings don't decide whether it is open.</summary>
   public Action? close { get; init; }
}

/// <summary>A window with something in the middle and panes around it, which the user closes and resizes.</summary>
internal sealed class DockArea : Window
{
   private readonly PaneMemory memory;
   private readonly Tips tips;
   private readonly Dictionary<string, PaneCard> cards = [];

   /// <summary>Sizes while the window is shown, before and after a boundary was dragged.</summary>
   private readonly Dictionary<(string pane, bool is_height), int> sizes = [];

   private IReadOnlyList<DockPart> parts = [];
   private List<DockPart> open = [];
   private Element? main;
   private DockLayout layout = DockLayout.of(0, 0, [], 0);

   /// <summary>The boundary being dragged, and where the mouse and the pane's edge were at first.</summary>
   private DockBoundary? dragged;
   private int drag_start;
   private int size_at_start;

   /// <summary>Creates it.</summary>
   public DockArea(Element parent, PaneMemory memory) : base(parent)
   {
      this.memory = memory;
      tips = new Tips(this);
   }

   /// <summary>Raised when the user closed or opened a pane.</summary>
   public event Action? panes_changed;

   /// <summary>The panes as entries of a menu that open and close them.</summary>
   public IReadOnlyList<MenuEntry> pane_entries =>
      parts.Where(part => part.close is null)
           .Select(part => new MenuEntry(part.title, () => toggle(part.id)) { ticked = memory.is_open(part.id) })
           .ToList();

   /// <summary>The window of a pane, for its content to be created in.</summary>
   public PaneCard card_of(string pane)
   {
      if (!cards.TryGetValue(pane, out PaneCard? card))
      {
         card = cards[pane] = new PaneCard(this, tips, () => close(pane));
         card.show(false);
      }

      return card;
   }

   /// <summary>Shows what is in the middle, and the panes.</summary>
   public void show(Element wanted_main, IReadOnlyList<DockPart> wanted)
   {
      bool is_same = main == wanted_main && parts.Select(part => part.id).SequenceEqual(wanted.Select(part => part.id));
      main = wanted_main;
      parts = wanted;

      foreach (DockPart part in parts)
      {
         card_of(part.id).show(part.title, part.content);
      }

      if (!is_same)
      {
         show_open();
      }
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      layout = DockLayout.of(w, h, open.Select(as_resized).ToList(), Metrics.SPACING);
      main?.place(layout.main);

      for (int i = 0; i < open.Count; i++)
      {
         cards[open[i].id].place(layout.panes[i]);
      }
   }

   /// <inheritdoc/>
   protected override nint? on_message(uint message, nint w, nint l)
   {
      switch (message)
      {
         case WindowMessage.SET_CURSOR when w == handle && boundary_at(mouse_place) is DockBoundary under:
            Win32.SetCursor(Win32.LoadCursorW(0, under.is_upright ? InputCode.CURSOR_SIZE_ACROSS
                                                                  : InputCode.CURSOR_SIZE_ALONG));
            return 1;

         case WindowMessage.LEFT_DOWN when boundary_at((low(l), high(l))) is DockBoundary pressed:
            start_drag(pressed, low(l), high(l));
            return 0;

         case WindowMessage.MOUSE_MOVE when dragged is DockBoundary boundary:
            resize(boundary, boundary.is_upright ? low(l) : high(l));
            return 0;

         case WindowMessage.LEFT_UP:
            Win32.ReleaseCapture();
            return 0;

         case WindowMessage.CAPTURE_CHANGED when dragged is DockBoundary boundary:
            dragged = null;
            (string, bool) key = key_of(boundary);
            memory.resize(open[boundary.pane].id, boundary.is_height, sizes[key]);
            return 0;

         default:
            return null;
      }
   }

   private bool is_shown(DockPart part) => part.close is not null || memory.is_open(part.id);

   private void show_open()
   {
      open = parts.Where(is_shown).ToList();

      foreach ((string pane, PaneCard card) in cards)
      {
         card.show(open.Any(part => part.id == pane));
      }

      // The Tab key goes the way the eye does.
      stack([
         .. open.Where(part => part.pane.side == DockSide.Left).Select(part => cards[part.id]),
         .. main is null ? Array.Empty<Element>() : [main],
         .. open.Where(part => part.pane.side != DockSide.Left).Select(part => cards[part.id]),
      ]);
      arrange_again();
   }

   private void arrange_again()
   {
      int before = moves;
      (int w, int h) = inner_size;
      arrange(w, h);
      redraw_moved(before);
   }

   private void toggle(string pane)
   {
      memory.toggle(pane);
      show_open();
      panes_changed?.Invoke();
   }

   private void close(string pane)
   {
      if (parts.FirstOrDefault(part => part.id == pane)?.close is Action own)
      {
         own();
      }
      else
      {
         toggle(pane);
      }
   }

   private DockPane as_resized(DockPart part)
   {
      return part.pane with
      {
         size = size_of(part.id, false) ?? part.pane.size, height = size_of(part.id, true) ?? part.pane.height,
      };
   }

   private int? size_of(string pane, bool is_height)
   {
      return sizes.TryGetValue((pane, is_height), out int size) ? size : memory.size(pane, is_height);
   }

   // -- the boundaries --------------------------------------------------------------------------------------------

   private (int x, int y) mouse_place
   {
      get
      {
         Win32.GetCursorPos(out Point at);
         Win32.ScreenToClient(handle, ref at);
         return (at.x, at.y);
      }
   }

   private DockBoundary? boundary_at((int x, int y) at)
   {
      foreach (DockBoundary boundary in layout.boundaries)
      {
         if (!boundary.place.cut_to(new PixelRect(at.x, at.y, 1, 1)).is_empty)
         {
            return boundary;
         }
      }

      return null;
   }

   private (string pane, bool is_height) key_of(DockBoundary boundary) => (open[boundary.pane].id, boundary.is_height);

   private void start_drag(DockBoundary boundary, int x, int y)
   {
      // Sizes that gave way for want of room become the real ones, so the boundary stays under the mouse.
      foreach (DockBoundary other in layout.boundaries)
      {
         sizes[key_of(other)] = length_of(other);
      }

      dragged = boundary;
      drag_start = boundary.is_upright ? x : y;
      size_at_start = length_of(boundary);
      Win32.SetCapture(handle);
   }

   private int length_of(DockBoundary boundary)
   {
      PixelRect pane = layout.panes[boundary.pane];
      return boundary.is_upright ? pane.w : pane.h;
   }

   private void resize(DockBoundary boundary, int at)
   {
      sizes[key_of(boundary)] = Math.Max(DockLayout.LEAST_SIZE, size_at_start + boundary.direction * (at - drag_start));
      arrange_again();
   }
}
