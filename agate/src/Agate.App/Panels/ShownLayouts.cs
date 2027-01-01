using Agate.App.Controls;
using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Panels;
using Button = Agate.App.Controls.Button;

namespace Agate.App.Panels;

/// <summary>Nodes beside or below each other. A row without free space to share breaks into lines.</summary>
internal sealed class ShownStack(ShownPlace place, bool is_row) : Shown(place)
{
   private readonly ShownChildren children = new(place);

   /// <inheritdoc/>
   public override IEnumerable<Element> elements => children.shown.SelectMany(child => child.elements);

   /// <inheritdoc/>
   protected override IEnumerable<Shown> inside => children.shown;

   /// <inheritdoc/>
   protected override bool is_control => false;

   private bool shares_space => children.shown.Any(child => child.weight > 0);

   /// <inheritdoc/>
   public override void arrange(PixelRect at)
   {
      if (!is_row)
      {
         arrange_column(at);
         return;
      }

      List<List<(Shown child, int x, int w)>> rows = lines(at.w);

      foreach (List<(Shown child, int x, int w)> line in rows)
      {
         int h = shares_space && rows.Count == 1 ? at.h : line.Max(entry => entry.child.wanted_height(entry.w));

         foreach ((Shown child, int x, int w) in line)
         {
            // Level with the boxes of labelled fields beside it.
            int own_h = child.weight > 0 ? h : Math.Min(h, child.wanted_height(w));
            child.arrange(new PixelRect(at.x + x, at.y + h - own_h, w, own_h));
         }

         at = at with { y = at.y + h + Metrics.SPACING };
      }
   }

   /// <inheritdoc/>
   public override void remove()
   {
      foreach (Shown child in children.shown)
      {
         child.remove();
      }
   }

   /// <inheritdoc/>
   protected override void show(Node? before) => children.update(node.children);

   /// <inheritdoc/>
   protected override int natural_width()
   {
      IReadOnlyList<Shown> shown = children.shown;
      return is_row ? shown.Sum(child => child.wanted_width) + spacing(shown.Count)
                    : shown.Select(child => child.wanted_width).DefaultIfEmpty().Max();
   }

   /// <inheritdoc/>
   protected override int natural_height(int w) => height(w, (child, width) => child.wanted_height(width));

   /// <inheritdoc/>
   protected override int natural_least_height(int w)
   {
      return height(w, (child, width) => child.weight > 0 ? child.least_height(width) : child.wanted_height(width));
   }

   private static int spacing(int count) => Math.Max(0, count - 1) * Metrics.SPACING;

   private int height(int w, Func<Shown, int, int> height_of)
   {
      if (!is_row)
      {
         return children.shown.Sum(child => height_of(child, w)) + spacing(children.shown.Count);
      }

      List<List<(Shown child, int x, int w)>> rows = lines(w);
      return rows.Sum(line => line.Max(entry => height_of(entry.child, entry.w))) + spacing(rows.Count);
   }

   private void arrange_column(PixelRect at)
   {
      IReadOnlyList<Shown> shown = children.shown;
      int[] heights = LineLayout.share(shown.Select(c => (c.wanted_height(at.w), c.weight)).ToList(), at.h,
                                       Metrics.SPACING);
      int y = at.y;

      for (int i = 0; i < shown.Count; i++)
      {
         shown[i].arrange(new PixelRect(at.x, y, at.w, heights[i]));
         y += heights[i] + Metrics.SPACING;
      }
   }

   /// <summary>Where the entries of a row go.</summary>
   private List<List<(Shown child, int x, int w)>> lines(int room)
   {
      IReadOnlyList<Shown> shown = children.shown;

      if (shown.Count == 0)
      {
         return [];
      }

      List<int> least = shown.Select(child => child.weight > 0 ? child.least_row_width : child.wanted_width).ToList();

      // Fields that share the space go on in the next line too, before they get too narrow to read their hints.
      bool breaks = !shares_space || shown.All(child => child.weight <= 0 || child.is_one_line) &&
                    least.Sum() + spacing(least.Count) > room;
      List<List<int>> broken = breaks ? LineLayout.wrap(least, room, Metrics.SPACING)
                                      : [Enumerable.Range(0, shown.Count).ToList()];
      List<List<(Shown child, int x, int w)>> placed = [];

      foreach (List<int> line in broken)
      {
         int x = 0;
         List<(Shown child, int x, int w)> entries = [];
         int[] widths = shares_space
            ? LineLayout.share(line.Select(i => (shown[i].wanted_width, shown[i].weight)).ToList(), room,
                               Metrics.SPACING)
            : line.Select(i => Math.Min(room, shown[i].wanted_width)).ToArray();

         for (int i = 0; i < line.Count; i++)
         {
            entries.Add((shown[line[i]], x, widths[i]));
            x += widths[i] + Metrics.SPACING;
         }

         placed.Add(entries);
      }

      return placed;
   }
}

/// <summary>Panes with boundaries the user drags.</summary>
internal sealed class ShownSplit : Shown
{
   private const int DEFAULT_SIZE = 220;

   /// <summary>Height below which panes beside each other are no longer of use, though each of them scrolls.</summary>
   private const int LEAST_BESIDE = 240;

   private readonly ShownChildren children;
   private readonly Panes panes;
   private readonly bool is_horizontal;

   /// <summary>Creates the panes.</summary>
   public ShownSplit(ShownPlace place, bool is_horizontal) : base(place)
   {
      this.is_horizontal = is_horizontal;
      panes = new Panes(place.parent, this);
      children = new ShownChildren(place with { parent = panes });
   }

   /// <inheritdoc/>
   public override IEnumerable<Element> elements => [panes];

   /// <inheritdoc/>
   protected override IEnumerable<Shown> inside => children.shown;

   /// <inheritdoc/>
   protected override bool is_control => false;

   /// <inheritdoc/>
   public override void arrange(PixelRect at)
   {
      panes.place(at);
      panes.arrange_now();
   }

   /// <inheritdoc/>
   public override void stack_inside()
   {
      Element.stack(children.shown.SelectMany(child => child.elements));
      base.stack_inside();
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Split split = (Split)node;
      children.update(is_horizontal ? split.panes.Select(scrolling) : split.panes);

      // A pane's size is the user's once it is shown.
      for (int i = panes.sizes.Count; i < split.panes.Count; i++)
      {
         double? size = is_horizontal ? split.panes[i].width : split.panes[i].height;
         panes.sizes.Add((int)(size ?? DEFAULT_SIZE));
      }

      panes.sizes.RemoveRange(split.panes.Count, panes.sizes.Count - split.panes.Count);
   }

   /// <inheritdoc/>
   protected override int natural_width()
   {
      return is_horizontal ? children.shown.Select((child, i) => child.weight > 0 ? child.wanted_width : panes.sizes[i])
                                     .Sum() + (children.shown.Count - 1) * Metrics.SPACING
                           : children.shown.Select(child => child.wanted_width).DefaultIfEmpty().Max();
   }

   /// <inheritdoc/>
   protected override int natural_height(int w) => height(w, (child, width) => child.wanted_height(width));

   /// <inheritdoc/>
   protected override int natural_least_height(int w)
   {
      int least = height(w, (child, width) => child.least_height(width));
      return is_horizontal ? Math.Max(least, Math.Min(LEAST_BESIDE, natural_height(w))) : least;
   }

   /// <summary>A pane that scrolls by itself: a tall one does not take the ends of those beside it out of sight.
   /// </summary>
   private static Node scrolling(Node pane)
   {
      return pane is Column or Row or Group or Jade.Core.Panels.Tabs or Split { is_horizontal: false }
         ? new Scroll(pane) { key = pane.key, weight = pane.weight, width = pane.width, height = pane.height }
         : pane;
   }

   private int height(int w, Func<Shown, int, int> height_of)
   {
      if (is_horizontal)
      {
         int[] widths = panes.lengths(w);
         return children.shown.Select((child, i) => height_of(child, widths[i])).DefaultIfEmpty().Max();
      }

      return children.shown.Select((child, i) => child.weight > 0 ? height_of(child, w) : panes.sizes[i]).Sum() +
             (children.shown.Count - 1) * Metrics.SPACING;
   }

   /// <summary>The window around the panes: what is free between them is the boundaries.</summary>
   private sealed class Panes(Element parent, ShownSplit owner) : Window(parent)
   {
      private const int LEAST_SIZE = 60;
      private const int NONE = -1;

      private int dragged = NONE;

      /// <summary>Whether the user has chosen the sizes.</summary>
      private bool is_dragged;
      private int drag_start;
      private int size_at_start;

      /// <summary>The panes' sizes where they don't share the free space.</summary>
      public List<int> sizes { get; } = [];

      /// <summary>The panes' lengths in a window of a length.</summary>
      public int[] lengths(int room)
      {
         return LineLayout.share(owner.children.shown.Select((c, i) => (sizes[i], c.weight)).ToList(), room,
                                 Metrics.SPACING, least_free(room));
      }

      /// <summary>What a pane that takes the free space gets at least: enough to read in, or a fair part. Until the
      /// user drags a boundary, it is the main one, so those beside it give way earlier.</summary>
      private int least_free(int room)
      {
         const int LEAST_READABLE = 190;
         const double MAIN_PART = 0.4;

         if (!owner.is_horizontal)
         {
            return LineLayout.LEAST_SHARE;
         }

         int least = Math.Min(LEAST_READABLE, room / Math.Max(1, sizes.Count));
         int sharing = owner.children.shown.Count(child => child.weight > 0);
         return is_dragged || sharing == 0 ? least : Math.Max(least, (int)(room * MAIN_PART / sharing));
      }

      /// <summary>Places the panes again.</summary>
      public void arrange_now()
      {
         (int w, int h) = inner_size;
         arrange(w, h);
      }

      /// <inheritdoc/>
      protected override void arrange(int w, int h)
      {
         int[] all = lengths(owner.is_horizontal ? w : h);
         int start = 0;

         for (int i = 0; i < all.Length; i++)
         {
            owner.children.shown[i].arrange(owner.is_horizontal ? new PixelRect(start, 0, all[i], h)
                                                                : new PixelRect(0, start, w, all[i]));
            start += all[i] + Metrics.SPACING;
         }
      }

      /// <inheritdoc/>
      protected override nint? on_message(uint message, nint w, nint l)
      {
         int at = owner.is_horizontal ? low(l) : high(l);

         switch (message)
         {
            case WindowMessage.SET_CURSOR when w == handle:
               Win32.SetCursor(Win32.LoadCursorW(0, owner.is_horizontal ? InputCode.CURSOR_SIZE_ACROSS
                                                                        : InputCode.CURSOR_SIZE_ALONG));
               return 1;

            case WindowMessage.LEFT_DOWN when boundary_at(at) is int boundary and >= 0:
               start_drag(boundary, at);
               return 0;

            case WindowMessage.MOUSE_MOVE when dragged != NONE:
               resize_pane(at);
               return 0;

            case WindowMessage.LEFT_UP:
               Win32.ReleaseCapture();
               return 0;

            case WindowMessage.CAPTURE_CHANGED:
               dragged = NONE;
               return 0;

            default:
               return null;
         }
      }

      /// <summary>The boundary at a place, by the pane before it, or -1.</summary>
      private int boundary_at(int at)
      {
         int[] all = own_lengths();
         int end = 0;

         for (int i = 0; i < all.Length - 1; i++)
         {
            end += all[i];

            if (at >= end && at < end + Metrics.SPACING)
            {
               return i;
            }

            end += Metrics.SPACING;
         }

         return NONE;
      }

      private int[] own_lengths()
      {
         (int w, int h) = inner_size;
         return lengths(owner.is_horizontal ? w : h);
      }

      private void start_drag(int boundary, int at)
      {
         // The boundary resizes the pane beside it that has a size of its own.
         IReadOnlyList<Shown> shown = owner.children.shown;
         dragged = shown[boundary].weight > 0 && shown[boundary + 1].weight <= 0 ? boundary + 1 : boundary;

         // Sizes shrunk for want of room become the real ones.
         int[] all = own_lengths();

         for (int i = 0; i < all.Length; i++)
         {
            sizes[i] = all[i];
         }

         is_dragged = true;
         drag_start = at;
         size_at_start = (dragged == boundary ? 1 : -1) * all[dragged];
         Win32.SetCapture(handle);
      }

      private void resize_pane(int at)
      {
         int[] all = own_lengths();
         int free = all.Where((_, i) => owner.children.shown[i].weight > 0).Sum() + all[dragged];
         int wanted = Math.Abs(size_at_start) + Math.Sign(size_at_start) * (at - drag_start);
         sizes[dragged] = Math.Clamp(wanted, LEAST_SIZE, Math.Max(LEAST_SIZE, free - least_free(all.Sum())));
         arrange_now();
      }
   }
}

/// <summary>A node that scrolls.</summary>
internal sealed class ShownScroll : Shown
{
   private readonly ScrollPane pane;
   private readonly ShownChildren children;
   private readonly bool is_picture;

   /// <summary>Creates the pane. A form is as wide as its place; a picture may be wider.</summary>
   public ShownScroll(ShownPlace place, bool is_picture) : base(place)
   {
      this.is_picture = is_picture;
      pane = new ScrollPane(place.parent, is_picture);
      children = new ShownChildren(place with { parent = pane.inside, scrolls_pictures = is_picture });
      pane.fill(size_for, content_at => children.shown[0].arrange(content_at));
   }

   /// <inheritdoc/>
   public override IEnumerable<Element> elements => [pane];

   /// <inheritdoc/>
   protected override IEnumerable<Shown> inside => children.shown;

   /// <inheritdoc/>
   protected override bool is_control => false;

   /// <inheritdoc/>
   public override bool can_show(Node other)
   {
      return base.can_show(other) && ((Scroll)other).content is Canvas == is_picture;
   }

   /// <inheritdoc/>
   public override void arrange(PixelRect at)
   {
      pane.place(at);
      pane.rearrange();
   }

   /// <inheritdoc/>
   public override void stack_inside()
   {
      Element.stack(children.shown[0].elements);
      base.stack_inside();
   }

   /// <inheritdoc/>
   protected override void show(Node? before) => children.update([((Scroll)node).content]);

   /// <inheritdoc/>
   protected override int natural_width() => children.shown[0].wanted_width;

   /// <inheritdoc/>
   protected override int natural_height(int w) => children.shown[0].wanted_height(w);

   /// <inheritdoc/>
   protected override int natural_least_height(int w) => Math.Min(LEAST_VIEW, natural_height(w));

   private (int w, int h) size_for(int w)
   {
      Shown content = children.shown[0];
      return (is_picture ? content.wanted_width : w, content.weight > 0 ? content.least_height(w)
                                                                        : content.wanted_height(w));
   }
}

/// <summary>A titled frame around a node.</summary>
internal sealed class ShownGroup(ShownPlace place) : Shown(place)
{
   private readonly ShownChildren children = new(place);
   private readonly GroupBox box = new(place.parent);

   /// <inheritdoc/>
   public override IEnumerable<Element> elements => [.. children.shown[0].elements, box];

   /// <inheritdoc/>
   protected override IEnumerable<Shown> inside => children.shown;

   /// <inheritdoc/>
   protected override bool is_control => false;

   /// <inheritdoc/>
   public override bool can_show(Node other) => base.can_show(other) && other is Group { folds: false };

   /// <inheritdoc/>
   public override void arrange(PixelRect at)
   {
      box.place(at);
      children.shown[0].arrange(new PixelRect(at.x + GroupBox.EDGE, at.y + GroupBox.TOP,
                                              Math.Max(0, at.w - GroupBox.EDGE - GroupBox.EDGE),
                                              Math.Max(0, at.h - GroupBox.TOP - GroupBox.EDGE)));
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Group group = (Group)node;
      box.show(group.title);
      children.update([group.content]);
      home.tips.set(box.handle, group.tip);
   }

   /// <inheritdoc/>
   protected override int natural_width()
   {
      return Math.Max(children.shown[0].wanted_width, Fonts.measure(((Group)node).title).w + GroupBox.EDGE) +
             GroupBox.EDGE + GroupBox.EDGE;
   }

   /// <inheritdoc/>
   protected override int natural_height(int w) => children.shown[0].wanted_height(inner_width(w)) + around;

   /// <inheritdoc/>
   protected override int natural_least_height(int w) => children.shown[0].least_height(inner_width(w)) + around;

   private const int around = GroupBox.TOP + GroupBox.EDGE;

   private static int inner_width(int w) => Math.Max(1, w - GroupBox.EDGE - GroupBox.EDGE);
}

/// <summary>A heading that folds the node below it away.</summary>
internal sealed class ShownFold : Shown
{
   private const int INDENT = 12;

   private readonly ShownChildren children;
   private readonly Button heading;
   private bool is_open;

   /// <summary>Creates the heading.</summary>
   public ShownFold(ShownPlace place, bool is_open) : base(place)
   {
      this.is_open = is_open;
      children = new ShownChildren(place);
      heading = new Button(place.parent, "", turn, ButtonCode.STYLE_LEFT);
   }

   /// <inheritdoc/>
   public override IEnumerable<Element> elements => [heading, .. children.shown.SelectMany(child => child.elements)];

   /// <inheritdoc/>
   protected override IEnumerable<Shown> inside => children.shown;

   /// <inheritdoc/>
   protected override bool is_control => false;

   /// <inheritdoc/>
   public override bool can_show(Node other) => base.can_show(other) && other is Group { folds: true };

   /// <inheritdoc/>
   public override void arrange(PixelRect at)
   {
      heading.place(Metrics.take_top(ref at));

      if (is_open)
      {
         children.shown[0].arrange(at with { x = at.x + INDENT, w = Math.Max(0, at.w - INDENT) });
      }
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      Group group = (Group)node;
      heading.text = $"{(is_open ? "\u2212" : "+")}  {Controls.Menu.plain(group.title)}";
      children.update(is_open ? [group.content] : []);
      home.tips.set(heading.handle, group.tip);
   }

   /// <inheritdoc/>
   protected override int natural_width()
   {
      const int EDGES = 40;
      int title = Fonts.measure(((Group)node).title).w + EDGES;
      return is_open ? Math.Max(title, children.shown[0].wanted_width + INDENT) : title;
   }

   /// <inheritdoc/>
   protected override int natural_height(int w)
   {
      return Metrics.ROW + (is_open ? Metrics.SPACING + children.shown[0].wanted_height(w - INDENT) : 0);
   }

   private void turn()
   {
      is_open = !is_open;
      update(node);
      home.view.rearrange();
   }
}

/// <summary>Tabs, of which the chosen one's content is shown.</summary>
internal sealed class ShownTabs : Shown
{
   private readonly ShownChildren children;
   private readonly TabBar bar;
   private readonly Ground ground;

   /// <summary>Creates the tabs.</summary>
   public ShownTabs(ShownPlace place) : base(place)
   {
      children = new ShownChildren(place);
      ground = new Ground(place.parent);
      bar = new TabBar(place.parent);
      bar.chosen += choose;
   }

   /// <inheritdoc/>
   public override IEnumerable<Element> elements => [.. children.shown[0].elements, ground, bar];

   /// <inheritdoc/>
   protected override IEnumerable<Shown> inside => children.shown;

   /// <inheritdoc/>
   protected override bool is_control => false;

   private Jade.Core.Panels.Tabs tabs => (Jade.Core.Panels.Tabs)node;

   /// <inheritdoc/>
   public override void arrange(PixelRect at)
   {
      PixelRect content = bar.inside(at);
      bar.place(at);
      ground.place(content);
      children.shown[0].arrange(content);
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      bar.show(tabs.tabs.Select(tab => tab.title).ToList(), tabs.tabs.ToList().FindIndex(t => t.id == tabs.selected));
      children.update([tabs.content]);
   }

   /// <inheritdoc/>
   protected override int natural_width() => children.shown[0].wanted_width + frame.w;

   /// <inheritdoc/>
   protected override int natural_height(int w) => children.shown[0].wanted_height(w - frame.w) + frame.h;

   /// <inheritdoc/>
   protected override int natural_least_height(int w) => children.shown[0].least_height(w - frame.w) + frame.h;

   /// <summary>The room the tabs and the frame take.</summary>
   private (int w, int h) frame
   {
      get
      {
         const int SAMPLE = 1000;
         PixelRect inner = bar.inside(new PixelRect(0, 0, SAMPLE, SAMPLE));
         return (SAMPLE - inner.w, SAMPLE - inner.h);
      }
   }

   private void choose(int position)
   {
      // The panel decides which tab is in front.
      string id = tabs.tabs[position].id;

      if (id != tabs.selected)
      {
         tabs.select(id);
      }

      update(node);
   }

   /// <summary>What lies behind the content: the system's tabs have another color than the texts on them.</summary>
   private sealed class Ground(Element parent) : Window(parent, WindowStyle.CLIP_SIBLINGS)
   {
   }
}
