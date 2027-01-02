using Agate.App.Controls;
using Agate.App.Maps;
using Agate.App.Native;
using Agate.App.Panels;
using Agate.Painting;
using Jade.Core.Pages.Native;
using Jade.Core.Panels;
using Label = Jade.Core.Panels.Label;

namespace Agate.App.Classic;

/// <summary>A page: its tools, the page itself between its panes, and below what it tells.</summary>
internal sealed class PageFrame : Window
{
   /// <summary>The most height the tools take, and the remarks.</summary>
   private const int MOST_TOOLS = 160;
   private const int MOST_REMARKS = 110;

   /// <summary>A remark up to this length is shown in the status bar.</summary>
   private const int STATUS_LETTERS = 100;

   private readonly Action catch_up;
   private readonly DockArea dock;
   private readonly NodeView tools;
   private readonly NodeView remarks;
   private readonly Dictionary<string, NodeView> panes = [];
   private NodeView? main;
   private MapView? map;
   private string map_details = "";

   /// <summary>Creates it.</summary>
   /// <param name="parent">The window it is in.</param>
   /// <param name="memory">Remembers the panes.</param>
   /// <param name="catch_up">Shows the changes that wait to be shown.</param>
   public PageFrame(Element parent, PaneMemory memory, Action catch_up) : base(parent)
   {
      this.catch_up = catch_up;
      tools = new NodeView(this, catch_up);
      dock = new DockArea(this, memory);
      remarks = new NodeView(this, catch_up);
      tools.view.updated += arrange_again;
      remarks.view.updated += arrange_again;
      dock.panes_changed += () => panes_changed?.Invoke();
      stack([tools.view, dock, remarks.view]);
   }

   /// <summary>Raised when the user closed or opened a pane.</summary>
   public event Action? panes_changed;

   /// <summary>Raised when <see cref="details"/> changed.</summary>
   public event Action? details_changed;

   /// <summary>The page's panes, as entries of a menu.</summary>
   public IReadOnlyList<MenuEntry> pane_entries => dock.pane_entries;

   /// <summary>What the page tells in the status bar.</summary>
   public string details => map is null ? short_remark : map_details;

   private string short_remark = "";

   /// <summary>Shows a page.</summary>
   /// <param name="layout">The page.</param>
   /// <param name="page_remarks">What the page around it tells.</param>
   public void show(PageLayout layout, IReadOnlyList<Node> page_remarks)
   {
      List<Node> told = [.. page_remarks, .. layout.foot];
      told.RemoveAll(remark => remark is Label { text.Length: 0 });
      short_remark = told is [Label { style: TextStyle.Normal or TextStyle.Muted, text.Length: < STATUS_LETTERS } only]
         ? only.text
         : "";
      remarks.show(short_remark.Length > 0 ? [] : told);
      tools.show(layout.tools);

      if (layout.main is MapEditor editor)
      {
         show_map(editor);
      }
      else
      {
         main ??= new NodeView(dock, catch_up);
         main.show([layout.main]);
         dock.show(main.view, layout.panes.Select(part_of).ToList());
      }

      details_changed?.Invoke();
   }

   /// <summary>Lets go of the panels shown, which may live longer.</summary>
   public void let_go()
   {
      map?.open(null);

      foreach (NodeView view in panes.Values.Append(tools).Append(remarks))
      {
         view.view.let_go();
      }

      main?.view.let_go();
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      PixelRect space = new(0, 0, w, h);
      int tools_height = Math.Min(MOST_TOOLS, tools.height(w));
      int remarks_height = Math.Min(MOST_REMARKS, remarks.height(w));
      tools.view.place(tools_height > 0 ? Metrics.take_top(ref space, tools_height) : default);
      remarks.view.place(remarks_height > 0 ? Metrics.take_bottom(ref space, remarks_height) : default);
      dock.place(space);
   }

   private void arrange_again()
   {
      int before = moves;
      (int w, int h) = inner_size;
      arrange(w, h);
      redraw_moved(before);
   }

   private void show_map(MapEditor editor)
   {
      if (map is null)
      {
         map = new MapView(dock, dock.card_of);
         map.described += text =>
         {
            map_details = text;
            details_changed?.Invoke();
         };
      }

      if (map.session != editor.session)
      {
         map.open(editor.session);
      }

      dock.show(map, map.parts);
   }

   private DockPart part_of(PagePane pane)
   {
      if (!panes.TryGetValue(pane.id, out NodeView? view))
      {
         view = panes[pane.id] = new NodeView(dock.card_of(pane.id), catch_up);
      }

      view.show([pane.content]);
      DockSide side = pane.dock switch
      {
         PaneDock.Start => DockSide.Left,
         PaneDock.End => DockSide.Right,
         _ => DockSide.Bottom,
      };
      return new DockPart(pane.id, pane.title, new DockPane(side, (int)pane.size), view.view);
   }

   /// <summary>Shows some nodes of a page below each other.</summary>
   private sealed class NodeView
   {
      private readonly FormPanel panel;
      private IReadOnlyList<Node> nodes = [];

      public NodeView(Element parent, Action catch_up)
      {
         panel = new FormPanel(_ => nodes.Count == 1 ? nodes[0] : new Column([.. nodes]));
         view = new PanelView(parent, panel, catch_up: catch_up, is_arranged: true);
      }

      public PanelView view { get; }

      public int height(int w) => nodes.Count == 0 ? 0 : view.wanted_height(w);

      public void show(IReadOnlyList<Node> wanted)
      {
         // Nothing stays nothing.
         if (wanted.Count > 0 || nodes.Count > 0)
         {
            nodes = wanted;
            panel.refresh();
            view.show_waiting();
         }
      }
   }
}
