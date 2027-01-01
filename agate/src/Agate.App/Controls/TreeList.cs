using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Compilers;

namespace Agate.App.Controls;

/// <summary>What a node of a <see cref="TreeList"/> shows.</summary>
/// <param name="label">Its text.</param>
/// <param name="look">How the text looks.</param>
/// <param name="ticked">Whether it is ticked; null: it has no check box.</param>
/// <param name="picture">A small picture before the text, or null.</param>
/// <param name="tip">What the mouse shows over it, or null.</param>
internal sealed record TreeRow(string label, LabelLook look = LabelLook.Plain, bool? ticked = null,
                               PixelImage? picture = null, string? tip = null);

/// <summary>A tree of names. Its nodes are numbers the system gives.</summary>
internal sealed unsafe class TreeList : SystemControl, ICarryTarget
{
   /// <summary>The place above the top nodes.</summary>
   public const nint TOP = TreeCode.ROOT;

   private const uint STYLE = WindowStyle.TAB_STOP | TreeCode.STYLE_KEEP_SELECTION | TreeCode.STYLE_TIPS;
   private const uint BRANCHES = TreeCode.STYLE_BUTTONS | TreeCode.STYLE_LINES | TreeCode.STYLE_LINES_AT_ROOT;

   private static ImageStrip? ticks;

   private readonly Dictionary<nint, TreeRow> rows = [];
   private ImageStrip? pictures;
   private Dictionary<PixelImage, int> known_pictures = new(ReferenceEqualityComparer.Instance);
   private nint chosen_node;

   /// <summary>Creates the tree.</summary>
   /// <param name="parent">The window it is in.</param>
   /// <param name="has_branches">Whether nodes can be opened: else it is a plain list.</param>
   public TreeList(Element parent, bool has_branches = true) : base(
      parent, "SysTreeView32", "", STYLE | (has_branches ? BRANCHES : 0), WindowStyle.EX_CLIENT_EDGE)
   {
      ticks ??= ImageStrip.make_ticks();
   }

   /// <summary>Raised with the node the user chose.</summary>
   public event Action<nint>? chosen;

   /// <summary>Raised with a node on a double click or Enter.</summary>
   public event Action<nint>? activated;

   /// <summary>Raised with a node whose check box was clicked, and the state it should get.</summary>
   public event Action<nint, bool>? ticked;

   /// <summary>Raised with a node the user opened or closed, and whether it is open.</summary>
   public event Action<nint, bool>? opened;

   /// <summary>Raised with the node under a right click, or 0 beside every node.</summary>
   public event Action<nint>? right_clicked;

   /// <summary>Raised with a node that was dragged somewhere.</summary>
   public event Action<nint, TreeDrop>? dropped;

   /// <summary>Tells whether a node can be chosen; null: every one can.</summary>
   public Func<nint, bool>? can_choose { get; set; }

   /// <summary>Whether nodes can be dragged.</summary>
   public bool can_drag { get; set; }

   /// <summary>Whether other nodes can be dropped into a node; without it, into every one. The lower half of one that
   /// takes nothing in means "after it".</summary>
   public Func<nint, bool>? can_hold { get; set; }

   /// <summary>Tells whether a node can be dragged; null: every one can.</summary>
   public Func<nint, bool>? can_move { get; set; }

   /// <summary>Says where a node really goes that is held over a place, null for nowhere; null: right there.</summary>
   public Func<TreeDrop, TreeDrop?>? find_drop { get; set; }

   /// <summary>Takes texts carried here from a picture; null: none are taken.</summary>
   public Action<string>? receive { get; set; }

   /// <inheritdoc/>
   public bool takes_carried => is_enabled && receive is not null;

   /// <inheritdoc/>
   public void take_carried(string carried, Point place) => receive?.Invoke(carried);

   /// <summary>The chosen node, or 0.</summary>
   public nint selected
   {
      get => chosen_node;
      set
      {
         if (chosen_node != value)
         {
            quietly(() => send(TreeCode.SELECT, TreeCode.SELECT_CARET, value));
            chosen_node = value;
         }
      }
   }

   /// <summary>The first node on the screen, or 0.</summary>
   public nint first_visible
   {
      get => send(TreeCode.GET_NEXT, TreeCode.FIRST_VISIBLE);
      set => quietly(() => send(TreeCode.SELECT, TreeCode.FIRST_VISIBLE, value));
   }

   /// <inheritdoc/>
   protected override void move(PixelRect at)
   {
      bool had_room = inner_height > 0;
      base.move(at);

      // Without any room, showing the chosen node scrolled everything before it away.
      if (!had_room && at.h > 0)
      {
         first_visible = send(TreeCode.GET_NEXT, TreeCode.ROOT_NODE);

         // The system's own way to show a node would also scroll sideways, on ReactOS for good.
         if (rect_of(chosen_node) is Rect rect && rect.bottom > inner_height)
         {
            first_visible = chosen_node;
         }
      }
   }

   /// <summary>Changes many nodes without showing each step.</summary>
   public void rebuild(Action change)
   {
      send(WindowMessage.SET_REDRAW, 0);
      quietly(change);
      send(WindowMessage.SET_REDRAW, 1);
      Win32.InvalidateRect(handle, null, 1);
   }

   /// <summary>Removes every node.</summary>
   public void clear()
   {
      quietly(() => send(TreeCode.DELETE, 0, TreeCode.ROOT));
      rows.Clear();
      chosen_node = 0;
   }

   /// <summary>Gives the pictures of the nodes to come, so each gets the same room.</summary>
   public void set_pictures(IReadOnlyCollection<PixelImage> wanted)
   {
      const int SPACE = 2;

      if (wanted.All(known_pictures.ContainsKey) && (wanted.Count > 0 || pictures is null))
      {
         return;
      }

      known_pictures = new Dictionary<PixelImage, int>(ReferenceEqualityComparer.Instance);
      ImageStrip? old = pictures;
      pictures = null;

      if (wanted.Count > 0)
      {
         pictures = new ImageStrip(wanted.Max(p => p.w), wanted.Max(p => p.h));

         foreach (PixelImage picture in wanted)
         {
            known_pictures[picture] = pictures.add(picture);
         }

         // Windows makes room by itself, but only sometimes.
         int text_height = Fonts.measure("").h + SPACE;
         send(TreeCode.SET_ITEM_HEIGHT, Math.Max(text_height, wanted.Max(p => p.h) + SPACE));
      }

      send(TreeCode.SET_IMAGES, TreeCode.IMAGES_NORMAL, pictures?.handle ?? 0);
      old?.Dispose();
   }

   /// <summary>Adds a node after the others of its parent.</summary>
   public nint add(nint parent, string label) => add(parent, new TreeRow(label));

   /// <summary>Adds a node after the others of its parent.</summary>
   public nint add(nint parent, TreeRow row)
   {
      if (row.ticked is not null)
      {
         send(TreeCode.SET_IMAGES, TreeCode.IMAGES_STATE, ticks!.handle);
      }

      fixed (char* start = row.label)
      {
         TreeInsertion insertion = new() { parent = parent, after = TreeCode.LAST, item = describe(row, start) };
         nint node = send(TreeCode.INSERT, 0, (nint)(&insertion));
         rows[node] = row;
         return node;
      }
   }

   /// <summary>Shows a node differently.</summary>
   public void change(nint node, TreeRow row)
   {
      if (rows[node] == row)
      {
         return;
      }

      rows[node] = row;

      fixed (char* start = row.label)
      {
         TreeItem item = describe(row, start);
         item.mask |= TreeCode.MASK_HANDLE;
         item.item = node;
         send(TreeCode.SET_ITEM, 0, (nint)(&item));
      }

      invalidate_row(node);
   }

   /// <summary>Opens a node.</summary>
   public void open(nint node) => quietly(() => send(TreeCode.EXPAND, TreeCode.EXPAND_OPEN, node));

   /// <inheritdoc/>
   public override bool press_key(int key)
   {
      if (key == InputCode.KEY_ENTER && chosen_node != 0 && activated is not null)
      {
         activated(chosen_node);
         return true;
      }

      if (key == InputCode.KEY_SPACE && rows.GetValueOrDefault(chosen_node)?.ticked is bool is_on)
      {
         ticked?.Invoke(chosen_node, !is_on);
         return true;
      }

      return base.press_key(key);
   }

   /// <inheritdoc/>
   public override nint? on_notify(int code, nint details)
   {
      // Drawing goes on while the program changes the tree.
      if (code == CommonCode.CUSTOM_DRAW)
      {
         return color((DrawNotification*)details);
      }

      if (is_quiet)
      {
         return null;
      }

      switch (code)
      {
         case TreeCode.SELECTION_CHANGING:
            TreeNotification changing = *(TreeNotification*)details;
            nint wanted = changing.new_item.item;

            if (wanted == 0 || can_choose?.Invoke(wanted) != false)
            {
               return 0;
            }

            if (changing.action == TreeCode.ACTION_KEYBOARD)
            {
               go_past(changing.old_item.item, wanted);
            }

            return 1;

         case TreeCode.SELECTION_CHANGED:
            chosen_node = ((TreeNotification*)details)->new_item.item;
            chosen?.Invoke(chosen_node);
            break;

         case TreeCode.EXPANDED:
            TreeNotification change = *(TreeNotification*)details;
            opened?.Invoke(change.new_item.item, change.action != TreeCode.ACTION_COLLAPSE);
            break;

         case TreeCode.DRAG_STARTS when can_drag:
            nint held = ((TreeNotification*)details)->new_item.item;

            if (can_move?.Invoke(held) != false)
            {
               drag(held);
            }

            break;

         case TreeCode.WANTS_TIP:
            answer_tip((TipRequest*)details);
            break;

         case CommonCode.CLICK:
            TreeHit click = hit_under_mouse();

            if ((click.flags & TreeCode.ON_STATE_IMAGE) != 0 &&
                rows.GetValueOrDefault(click.item)?.ticked is bool is_on)
            {
               ticked?.Invoke(click.item, !is_on);
               return 1;
            }

            break;

         case CommonCode.DOUBLE_CLICK:
            TreeHit hit = hit_under_mouse();

            if ((hit.flags & TreeCode.ON_ITEM) != 0 && (hit.flags & TreeCode.ON_STATE_IMAGE) == 0 &&
                activated is not null)
            {
               activated(hit.item);
               return 1;
            }

            break;

         case CommonCode.RIGHT_CLICK:
            right_clicked?.Invoke(hit_under_mouse().item);
            return 1;
      }

      return null;
   }

   /// <summary>Has the keyboard go on to the next node behind one that can't be chosen.</summary>
   private void go_past(nint from, nint heading)
   {
      nint found = from;

      while (found != 0 && found != heading)
      {
         found = send(TreeCode.GET_NEXT, TreeCode.NEXT_VISIBLE, found);
      }

      nint direction = found == heading ? TreeCode.NEXT_VISIBLE : TreeCode.PREVIOUS_VISIBLE;
      found = heading;

      while (found != 0 && can_choose?.Invoke(found) == false)
      {
         found = send(TreeCode.GET_NEXT, direction, found);
      }

      if (found != 0)
      {
         // The tree is in the middle of refusing the heading.
         MessageLoop.later(() => send(TreeCode.SELECT, TreeCode.SELECT_CARET, found));
      }
   }

   private TreeItem describe(TreeRow row, char* label)
   {
      int tick = row.ticked switch
      {
         null => 0,
         false => 1,
         true => 2,
      };
      int picture = row.picture is null ? 0 : known_pictures.GetValueOrDefault(row.picture);
      return new TreeItem
      {
         mask = TreeCode.MASK_TEXT | TreeCode.MASK_STATE | TreeCode.MASK_IMAGE | TreeCode.MASK_SELECTED_IMAGE,
         text = label,
         state = (uint)tick << TreeCode.STATE_IMAGE_SHIFT | (row.look == LabelLook.Heading ? TreeCode.BOLD : 0),
         state_mask = TreeCode.STATE_IMAGE_MASK | TreeCode.BOLD,
         image = picture,
         selected_image = picture,
      };
   }

   private nint color(DrawNotification* drawing)
   {
      if (drawing->stage == CommonCode.DRAW_STARTS)
      {
         return CommonCode.DRAW_EACH_ENTRY;
      }

      if (drawing->stage == CommonCode.DRAW_ENTRY && (drawing->state & CommonCode.IS_SELECTED) == 0 &&
          rows.TryGetValue(drawing->item, out TreeRow? row) && Label.color_of(row.look) is uint wanted)
      {
         drawing->text_color = wanted;
      }

      return CommonCode.DRAW_AS_USUAL;
   }

   private void answer_tip(TipRequest* request)
   {
      if (rows.GetValueOrDefault(request->item)?.tip is string tip && request->text_size > 0)
      {
         int length = Math.Min(tip.Length, request->text_size - 1);
         tip.AsSpan(0, length).CopyTo(new Span<char>(request->text, length));
         request->text[length] = '\0';
      }
   }

   private void invalidate_row(nint node)
   {
      if (rect_of(node) is Rect rect)
      {
         Win32.InvalidateRect(handle, &rect, 1);
      }
   }

   private int inner_height
   {
      get
      {
         Win32.GetClientRect(handle, out Rect inner);
         return inner.bottom;
      }
   }

   private Rect? rect_of(nint node)
   {
      // The message's rectangle begins with the node it is asked for.
      Rect rect = new();
      *(nint*)&rect = node;
      return send(TreeCode.ITEM_RECT, 0, (nint)(&rect)) != 0 ? rect : null;
   }

   private TreeHit hit_under_mouse()
   {
      TreeHit hit = new();
      Win32.GetCursorPos(out hit.point);
      Win32.ScreenToClient(handle, ref hit.point);
      send(TreeCode.HIT_TEST, 0, (nint)(&hit));
      return hit;
   }

   // -- dragging --------------------------------------------------------------------------------------------------

   /// <summary>Follows the mouse with a node until the button comes up, and says where it was dropped.</summary>
   private void drag(nint node)
   {
      TreeDrop? target = null;
      bool is_over = false;
      Win32.SetCapture(handle);

      while (!is_over && Win32.GetMessageW(out Message message, 0, 0, 0) > 0)
      {
         switch (message.id)
         {
            case WindowMessage.MOUSE_MOVE:
               target = drop_target(node) is not TreeDrop over ? null : find_drop is null ? over : find_drop(over);
               mark(target);
               Win32.SetCursor(Win32.LoadCursorW(0, target is null ? InputCode.CURSOR_NO : InputCode.CURSOR_HAND));
               break;

            case WindowMessage.LEFT_UP:
               is_over = true;
               break;

            case WindowMessage.KEY_DOWN when message.w == InputCode.KEY_ESCAPE:
            case WindowMessage.RIGHT_DOWN:
               target = null;
               is_over = true;
               break;

            default:
               Win32.DispatchMessageW(message);
               break;
         }

         // Another window took the mouse: the drag is off.
         if (!is_over && Win32.GetCapture() != handle)
         {
            target = null;
            is_over = true;
         }
      }

      mark(null);
      Win32.ReleaseCapture();

      if (target is TreeDrop where)
      {
         dropped?.Invoke(node, where);
      }
   }

   private TreeDrop? drop_target(nint node)
   {
      // The upper part of a node means "before it", the rest "into it".
      const double EDGE = 0.3;
      const double MIDDLE = 0.5;
      Point mouse = hit_under_mouse().point;
      Win32.GetClientRect(handle, out Rect inside);

      if (mouse.x < 0 || mouse.y < 0 || mouse.x >= inside.right || mouse.y >= inside.bottom)
      {
         return null;
      }

      nint over = hit_under_mouse().item;

      if (over == node)
      {
         return null;
      }

      if (over == 0 || rect_of(over) is not Rect rect)
      {
         return new TreeDrop(0, DropSide.Into);
      }

      double part = (double)(mouse.y - rect.top) / (rect.bottom - rect.top);

      if (can_hold?.Invoke(over) == false)
      {
         return new TreeDrop(over, part < MIDDLE ? DropSide.Before : DropSide.After);
      }

      return new TreeDrop(over, part < EDGE ? DropSide.Before : DropSide.Into);
   }

   private unsafe void mark(TreeDrop? target)
   {
      TreeDrop shown = target ?? new TreeDrop(0, DropSide.Into);
      bool is_into = shown.side == DropSide.Into;

      quietly(() =>
      {
         send(TreeCode.SELECT, TreeCode.SELECT_TARGET, is_into ? shown.node : 0);
         send(TreeCode.SET_MARK, shown.side == DropSide.After ? 1 : 0, is_into ? 0 : shown.node);
      });

      // ReactOS leaves the old line on the screen.
      Win32.InvalidateRect(handle, null, 1);
   }
}

/// <summary>Where at a node another one was dropped.</summary>
internal enum DropSide
{
   /// <summary>Between it and the one above it.</summary>
   Before,

   /// <summary>On it.</summary>
   Into,

   /// <summary>Between it and the one below it.</summary>
   After,
}

/// <summary>Where a node was dropped.</summary>
/// <param name="node">The node there, or 0 for the free space.</param>
/// <param name="side">Where at the node.</param>
internal readonly record struct TreeDrop(nint node, DropSide side);
