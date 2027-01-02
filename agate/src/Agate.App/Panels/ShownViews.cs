using Agate.App.Classic;
using Agate.App.Controls;
using Agate.App.Maps;
using Agate.Painting;
using Jade.Core.Compilers;
using Jade.Core.Panels;

namespace Agate.App.Panels;

/// <summary>A node shown by one control that fills its place.</summary>
internal abstract class ShownView(ShownPlace place) : Shown(place)
{
   /// <summary>The control.</summary>
   protected abstract Element view { get; }

   /// <inheritdoc/>
   public override IEnumerable<Element> elements => [view];

   /// <inheritdoc/>
   public override void arrange(PixelRect at) => view.place(at);

   /// <inheritdoc/>
   protected override int natural_least_height(int w) => Math.Min(LEAST_VIEW, natural_height(w));
}

/// <summary>A list, with the buttons of its actions above it in the Windows view.</summary>
internal abstract class ShownList(ShownPlace place) : ShownView(place)
{
   private bool has_actions;

   /// <inheritdoc/>
   public override IEnumerable<Element> elements => actions is null ? [view] : [actions.bar, view];

   /// <inheritdoc/>
   protected override IEnumerable<Element> tipped => [view];

   /// <summary>The list's actions, once it has some.</summary>
   protected ActionBar? actions { get; private set; }

   /// <inheritdoc/>
   protected override int extra_height => has_actions ? ToolBar.HEIGHT : 0;

   /// <inheritdoc/>
   public override void arrange(PixelRect at)
   {
      actions?.bar.place(at with { h = ToolBar.HEIGHT });
      view.place(at with { y = at.y + extra_height, h = Math.Max(0, at.h - extra_height) });
   }

   /// <summary>Shows other actions.</summary>
   protected void show_actions(IReadOnlyList<ListAction> wanted)
   {
      has_actions = wanted.Count > 0;

      if (actions is null && has_actions)
      {
         actions = new ActionBar(home.parent);
         home.view.note_new_controls();
      }

      actions?.show(wanted, node.enabled);
   }

   /// <summary>Handles a key of an action.</summary>
   protected bool press_key(int key) => actions?.press_key(key) == true;

   /// <inheritdoc/>
   protected override int natural_least_height(int w) => Math.Min(LEAST_VIEW + extra_height, natural_height(w));
}

/// <summary>A list or tree.</summary>
internal sealed class ShownEntryList : ShownList
{
   private readonly TreeList tree;
   private readonly bool has_branches;
   private readonly Dictionary<string, nint> nodes = [];
   private readonly Dictionary<nint, ListEntry> entries = [];

   /// <summary>Entries the user opened or closed: they are not as the list starts.</summary>
   private readonly HashSet<string> turned = [];

   /// <summary>Creates the list.</summary>
   public ShownEntryList(ShownPlace place, EntryList list) : base(place)
   {
      has_branches = is_tree(list);
      tree = new TreeList(place.parent, has_branches)
      {
         can_choose = found => entries.GetValueOrDefault(found)?.selectable == true, key_pressed = press_key,
      };
      tree.chosen += found => user_did(() => choose(found));
      tree.activated += activate;
      tree.ticked += (found, is_on) => list_shown.tick?.Invoke(entries[found].id, is_on);
      tree.opened += turn;
      tree.right_clicked += open_menu;
      tree.dropped += drop;
   }

   /// <inheritdoc/>
   protected override Element view => tree;

   private EntryList list_shown => (EntryList)node;

   /// <inheritdoc/>
   public override bool can_show(Node other)
   {
      return base.can_show(other) && (has_branches || !is_tree((EntryList)other));
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      EntryList list = list_shown;
      show_actions(list.actions);
      tree.can_drag = list.move is not null || list.drop_into is not null;
      tree.receive = list.receive;
      tree.set_pictures(all(list.entries).Select(e => e.picture).OfType<PixelImage>()
                                         .Distinct(ReferenceEqualityComparer.Instance).Cast<PixelImage>().ToList());

      if (before is EntryList old && same_shape(old.entries, list.entries))
      {
         refresh(list.entries);
      }
      else
      {
         rebuild(list);
      }

      tree.selected = list.selected is not null ? nodes.GetValueOrDefault(list.selected) : 0;
   }

   /// <inheritdoc/>
   protected override int natural_width()
   {
      const int WIDTH = 170;
      return WIDTH;
   }

   /// <inheritdoc/>
   protected override int natural_height(int w)
   {
      const int FRAME = 6;
      const int MOST_ROWS = 14;
      const int LEAST_ROWS = 4;
      const int SPACE = 3;
      int picture = all(list_shown.entries).Select(e => e.picture?.h ?? 0).DefaultIfEmpty().Max();
      int row = Math.Max(Fonts.measure("").h, picture) + SPACE;
      return Math.Clamp(all(list_shown.entries).Count(), LEAST_ROWS, MOST_ROWS) * row + FRAME + extra_height;
   }

   private static bool is_tree(EntryList list) => list.entries.Any(entry => entry.entries.Count > 0);

   private static IEnumerable<ListEntry> all(IReadOnlyList<ListEntry> entries)
   {
      return entries.SelectMany(entry => all(entry.entries).Prepend(entry));
   }

   private static bool same_shape(IReadOnlyList<ListEntry> a, IReadOnlyList<ListEntry> b)
   {
      return a.Count == b.Count && a.Zip(b).All(pair => pair.First.id == pair.Second.id &&
                                                        same_shape(pair.First.entries, pair.Second.entries));
   }

   private static TreeRow row_of(ListEntry entry)
   {
      // The system's tree writes an entry's text in one color; the remark is set off by its place.
      string text = entry.detail is null ? entry.text : $"{entry.text}   {entry.detail}";
      return new TreeRow(text, Looks.of(entry.style), entry.ticked, entry.picture, entry.tip);
   }

   private void rebuild(EntryList list)
   {
      string? top = entries.GetValueOrDefault(tree.first_visible)?.id;
      tree.rebuild(() =>
      {
         tree.clear();
         nodes.Clear();
         entries.Clear();
         fill(TreeList.TOP, list.entries);

         if (top is not null && nodes.TryGetValue(top, out nint found))
         {
            tree.first_visible = found;
         }
      });
   }

   private void fill(nint parent, IReadOnlyList<ListEntry> wanted)
   {
      foreach (ListEntry entry in wanted)
      {
         nint made = tree.add(parent, row_of(entry));
         nodes[entry.id] = made;
         entries[made] = entry;
         fill(made, entry.entries);

         if (entry.entries.Count > 0 && list_shown.starts_expanded != turned.Contains(entry.id))
         {
            tree.open(made);
         }
      }
   }

   private void refresh(IReadOnlyList<ListEntry> wanted)
   {
      foreach (ListEntry entry in wanted)
      {
         nint shown = nodes[entry.id];
         entries[shown] = entry;
         tree.change(shown, row_of(entry));
         refresh(entry.entries);
      }
   }

   private void choose(nint found)
   {
      if (entries.TryGetValue(found, out ListEntry? entry) && entry.id != list_shown.selected)
      {
         list_shown.select(entry.id);
         home.view.show_later();
      }
   }

   private void activate(nint found)
   {
      if (entries.TryGetValue(found, out ListEntry? entry) && entry.selectable)
      {
         list_shown.activate?.Invoke(entry.id);
      }
   }

   private void turn(nint found, bool is_open)
   {
      if (!entries.TryGetValue(found, out ListEntry? entry))
      {
         return;
      }

      if (is_open == list_shown.starts_expanded)
      {
         turned.Remove(entry.id);
      }
      else
      {
         turned.Add(entry.id);
      }
   }

   private void open_menu(nint found)
   {
      ListEntry? entry = entries.GetValueOrDefault(found);

      // The actions work on the picked entry, so the one under the mouse is picked first.
      if (list_shown.actions.Count > 0 && entry is { selectable: true } && entry.id != list_shown.selected)
      {
         choose(found);
         home.view.show_now();
      }

      if (ActionBar.merge(list_shown.menu?.Invoke(entry?.id) ?? [], actions) is { Count: > 0 } menu)
      {
         Controls.Menu.of(menu).pop_up();
      }
   }

   private void drop(nint dragged, TreeDrop where)
   {
      if (!entries.TryGetValue(dragged, out ListEntry? entry))
      {
         return;
      }

      string? target = entries.GetValueOrDefault(where.node)?.id;

      if (list_shown.drop_into is not null && (where.side != DropSide.Before || list_shown.move is null))
      {
         list_shown.drop_into(entry.id, target);
      }
      else
      {
         list_shown.move?.Invoke(entry.id, target);
      }
   }
}

/// <summary>A table.</summary>
internal sealed class ShownTable : ShownList
{
   private readonly GridList grid;

   /// <summary>Creates the table.</summary>
   public ShownTable(ShownPlace place) : base(place)
   {
      grid = new GridList(place.parent, place.tips) { key_pressed = press_key, menu_of = menu_of };
   }

   /// <inheritdoc/>
   protected override Element view => grid;

   /// <inheritdoc/>
   public override void remove()
   {
      grid.forget_heading();
      base.remove();
      grid.release();
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      show_actions(((Table)node).actions);
      grid.show((Table)node);
   }

   /// <inheritdoc/>
   protected override int natural_width()
   {
      const int WIDTH = 300;
      return WIDTH;
   }

   /// <inheritdoc/>
   protected override int natural_height(int w)
   {
      const int MOST_ROWS = 14;
      const int LEAST_ROWS = 3;
      const int SPACE = 5;
      const int HEADING = 24;
      const int SCROLL_BAR = 20;
      return Math.Clamp(((Table)node).rows.Count, LEAST_ROWS, MOST_ROWS) * (Fonts.measure("").h + SPACE) + HEADING +
             SCROLL_BAR + extra_height;
   }

   private IReadOnlyList<MenuEntry> menu_of(int row)
   {
      Table table = (Table)node;

      // The actions work on the picked row, so the one under the mouse is picked first.
      if (table.actions.Count > 0 && row >= 0 && row != table.selected_row)
      {
         table.select?.Invoke(row, 0);
         home.view.show_now();
      }

      return ActionBar.merge(((Table)node).menu?.Invoke(row) ?? [], actions);
   }
}

/// <summary>A picture that can be painted on.</summary>
internal sealed class ShownCanvas(ShownPlace place) : Shown(place)
{
   private readonly PictureView view = new(place.parent);

   /// <inheritdoc/>
   public override IEnumerable<Element> elements => [view];

   private Canvas picture => (Canvas)node;

   /// <inheritdoc/>
   public override void arrange(PixelRect at)
   {
      // Never larger than the picture, whose upper left corner is always seen.
      view.place(at with { w = Math.Min(at.w, natural_width()), h = Math.Min(at.h, natural_height(at.w)) });
   }

   /// <inheritdoc/>
   protected override void show(Node? before) => view.show(picture);

   /// <inheritdoc/>
   protected override int natural_width() => PicturePainter.length_of(picture.w, picture.zoom);

   /// <inheritdoc/>
   protected override int natural_height(int w) => PicturePainter.length_of(picture.h, picture.zoom);
}

/// <summary>A picture beside other things: where there is too little room, it scrolls by itself.</summary>
internal sealed class ShownWidePicture : Shown
{
   private readonly ScrollPane pane;
   private readonly ShownCanvas picture;
   private bool was_arranged;

   /// <summary>Creates the picture.</summary>
   public ShownWidePicture(ShownPlace place) : base(place)
   {
      pane = new ScrollPane(place.parent, true);
      picture = new ShownCanvas(place with { parent = pane.inside });
      pane.fill(_ => (picture.wanted_width, picture.wanted_height(0)), picture.arrange);
   }

   /// <inheritdoc/>
   public override IEnumerable<Element> elements => [pane];

   /// <inheritdoc/>
   protected override IEnumerable<Shown> inside => [picture];

   /// <inheritdoc/>
   protected override bool is_control => false;

   /// <inheritdoc/>
   public override void arrange(PixelRect at)
   {
      pane.place(at with { w = Math.Min(at.w, natural_width()), h = Math.Min(at.h, natural_height(at.w)) });
      pane.rearrange();

      if (was_arranged || at.w <= 0)
      {
         return;
      }

      was_arranged = true;
      Canvas canvas = (Canvas)node;

      // A preview may have nothing but background at its left edge; what is worked on starts at its left.
      if (at.w < natural_width() && canvas.pointer is null)
      {
         (int left, int width) = PicturePainter.content_across(canvas.paint());
         pane.show_across(PicturePainter.length_of(left, canvas.zoom), PicturePainter.length_of(width, canvas.zoom));
      }
   }

   /// <inheritdoc/>
   protected override void show(Node? before) => picture.update(node);

   /// <inheritdoc/>
   protected override int natural_width() => picture.wanted_width;

   /// <inheritdoc/>
   protected override int natural_height(int w)
   {
      return picture.wanted_height(w) + (w < picture.wanted_width ? ScrollPane.bar_height : 0);
   }
}

/// <summary>An editor for source text.</summary>
internal sealed class ShownCodeField : ShownView
{
   private readonly CodeBox box;

   /// <summary>Creates the editor.</summary>
   public ShownCodeField(ShownPlace place) : base(place)
   {
      box = new CodeBox(place.parent);
   }

   /// <inheritdoc/>
   protected override Element view => box;

   /// <inheritdoc/>
   public override void remove()
   {
      box.stop_waiting();
      base.remove();
   }

   /// <inheritdoc/>
   protected override void show(Node? before) => box.show((CodeField)node);

   /// <inheritdoc/>
   protected override int natural_width()
   {
      const int WIDTH = 400;
      return WIDTH;
   }

   /// <inheritdoc/>
   protected override int natural_height(int w)
   {
      const int HEIGHT = 300;
      return HEIGHT;
   }
}

/// <summary>A panel inside another one, shown and updated on its own.</summary>
internal sealed class ShownPanel(ShownPlace place, Jade.Core.Panels.Panel panel) : ShownView(place)
{
   private readonly PanelView panel_view = new(place.parent, panel, place.view);

   /// <inheritdoc/>
   protected override Element view => panel_view;

   /// <inheritdoc/>
   protected override bool is_control => false;

   /// <inheritdoc/>
   public override bool can_show(Node other)
   {
      return base.can_show(other) && other is Embedded embedded && embedded.panel == panel;
   }

   /// <inheritdoc/>
   public override void remove()
   {
      panel_view.let_go();
      base.remove();
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      // The panel says itself when it changed.
   }

   /// <inheritdoc/>
   protected override int natural_width() => panel_view.wanted_width;

   /// <inheritdoc/>
   protected override int natural_height(int w) => panel_view.wanted_height(w);
}

/// <summary>The map editor.</summary>
internal sealed class ShownMapEditor(ShownPlace place) : ShownView(place)
{
   private readonly MapView map = new(place.parent);

   /// <inheritdoc/>
   protected override Element view => map;

   /// <inheritdoc/>
   protected override bool is_control => false;

   /// <inheritdoc/>
   public override void remove()
   {
      map.open(null);
      base.remove();
   }

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      MapEditor editor = (MapEditor)node;

      if ((before as MapEditor)?.session != editor.session)
      {
         map.open(editor.session);
      }
   }

   /// <inheritdoc/>
   protected override int natural_width()
   {
      const int WIDTH = 700;
      return WIDTH;
   }

   /// <inheritdoc/>
   protected override int natural_height(int w)
   {
      const int HEIGHT = 440;
      return HEIGHT;
   }

   /// <inheritdoc/>
   protected override int natural_least_height(int w) => natural_height(w);
}
