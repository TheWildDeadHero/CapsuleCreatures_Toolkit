using Jade.App.Controls;
using Jade.App.Maps;
using Jade.App.Panels;
using Jade.Core.Pages.Native;
using Jade.Core.Panels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Button = Microsoft.UI.Xaml.Controls.Button;

namespace Jade.App.Native;

/// <summary>A page: its title and tools, the page itself between its panes, and what it tells below.</summary>
internal sealed partial class PageFrame : UserControl
{
   private const double EDGE = 16;

   /// <summary>The most of the page's width that panes take before the user resizes them.</summary>
   private const double PANES_SHARE = .6;

   /// <summary>Widest line of the help.</summary>
   private const double HELP_WIDTH = 480;

   private readonly PaneMemory memory;
   private readonly MapView map;
   private readonly TextBlock heading = new()
   {
      Style = (Style)Application.Current.Resources["SubtitleTextBlockStyle"],
      VerticalAlignment = VerticalAlignment.Center,
   };
   private readonly TextBlock help = Build.text();
   private readonly Button help_button;
   private readonly StackPanel tools = Build.column();
   private readonly Grid body = new();
   private readonly Grid page = Build.rows();
   private readonly RemarkList remarks = new();
   private readonly ShownChildren shown_tools = new();
   private readonly ShownChildren shown_main = new();
   private readonly Dictionary<string, PaneCard> cards = [];

   /// <summary>The size each open pane started with, and what gives the one it has now.</summary>
   private readonly Dictionary<string, (double start, Func<double> now)> sizes = [];

   private IReadOnlyList<Part> parts = [];
   private FrameworkElement? main;
   private string? laid_out_for;

   /// <summary>Creates it.</summary>
   /// <param name="memory">Remembers the panes.</param>
   /// <param name="map">The map editor, which outlives the page so that it keeps its place.</param>
   public PageFrame(PaneMemory memory, MapView map)
   {
      this.memory = memory;
      this.map = map;
      help.MaxWidth = HELP_WIDTH;
      help_button = Icons.button(Icons.HELP, "About this page", () => { });
      help_button.Flyout = new Flyout { Content = help };
      tools.Margin = new Thickness(0, 0, 0, Build.SPACING);
      Grid all = Build.rows((Build.row(heading, help_button), GridLength.Auto), (tools, GridLength.Auto),
                           (body, Build.share()), (remarks, GridLength.Auto));
      all.Padding = new Thickness(EDGE, Build.SPACING, EDGE, Build.SPACING);
      Content = all;

      // The panes' first widths depend on the room there is.
      body.SizeChanged += (_, _) => lay_out();
   }

   /// <summary>Raised when a pane was closed.</summary>
   public event Action? panes_changed;

   /// <summary>A pane, whoever draws what is in it.</summary>
   private sealed record Part(string id, string title, PaneDock dock, double size);

   /// <summary>The panes the page has now, as entries of a menu that open and close them.</summary>
   public IReadOnlyList<MenuEntry> pane_entries =>
      parts.Select(part => new MenuEntry(part.title, () => toggle(part.id)) { ticked = memory.is_open(part.id) })
           .ToList();

   /// <summary>Shows a page.</summary>
   /// <param name="title">Its name.</param>
   /// <param name="layout">The page.</param>
   /// <param name="page_remarks">What the page around it tells.</param>
   public void show(string title, PageLayout layout, IReadOnlyList<Node> page_remarks)
   {
      heading.Text = title;
      help.Text = layout.help;
      help_button.Visibility = layout.help.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
      remarks.show((Node[])[.. page_remarks, .. layout.foot]);

      if (layout.main is MapEditor editor)
      {
         show_map(editor);
      }
      else
      {
         show_panel(layout);
      }

      tools.Visibility = tools.Children.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
      lay_out();
   }

   /// <summary>Remembers the panes' sizes, before the page goes away or its panes change.</summary>
   public void remember_sizes()
   {
      // Only what the user dragged: a pane may also be narrower because the window is.
      foreach ((string pane, (double start, Func<double> now)) in sizes)
      {
         double size = now();

         if (size > 0 && Math.Abs(size - start) >= 1)
         {
            memory.resize(pane, size);
         }
      }
   }

   /// <summary>Lets go of the map editor, so that another frame can show it.</summary>
   public void release()
   {
      page.Children.Clear();
      tools.Children.Clear();

      foreach (PaneCard card in cards.Values)
      {
         card.empty();
      }
   }

   private void show_map(MapEditor editor)
   {
      if (main != map)
      {
         main = map;
         tools.Children.Clear();
         tools.Children.Add(map.tool_bar);
      }

      map.open(editor.session);
      parts = map.parts.Select(part =>
      {
         card_of(part.id).show(part.title, part.content);
         return new Part(part.id, part.title, part.dock, part.width);
      }).ToList();
   }

   private void show_panel(PageLayout layout)
   {
      (IReadOnlyList<Shown> rows, bool has_new_tools) = shown_tools.update(layout.tools);

      if (has_new_tools)
      {
         tools.Children.Clear();

         foreach (Shown row in rows)
         {
            tools.Children.Add(row.element);
         }
      }

      main = shown_main.update((Node[])[layout.main]).controls[0].element;
      parts = layout.panes.Select(pane =>
      {
         card_of(pane.id).show(pane);
         return new Part(pane.id, pane.title, pane.dock, pane.size);
      }).ToList();
   }

   private PaneCard card_of(string pane)
   {
      if (!cards.TryGetValue(pane, out PaneCard? card))
      {
         card = cards[pane] = new PaneCard(() => toggle(pane));
      }

      return card;
   }

   private void toggle(string pane)
   {
      memory.open(pane, !memory.is_open(pane));
      lay_out();
      panes_changed?.Invoke();
   }

   // -- layout ----------------------------------------------------------------------------------------------------

   /// <summary>Places the page and its open panes, unless they stand there already.</summary>
   private void lay_out()
   {
      List<Part> open = parts.Where(part => memory.is_open(part.id)).ToList();
      string wanted = $"{main?.GetHashCode()}|{string.Join('|', open.Select(part => part.id))}";

      if (wanted == laid_out_for || body.ActualWidth <= 0 || main is null)
      {
         return;
      }

      remember_sizes();
      laid_out_for = wanted;
      sizes.Clear();
      body.Children.Clear();
      body.RowDefinitions.Clear();
      page.Children.Clear();
      page.ColumnDefinitions.Clear();

      List<Part> sides = open.Where(part => part.dock != PaneDock.Bottom).ToList();
      double asked = sides.Sum(part => memory.size(part.id) ?? part.size);
      double scale = Math.Min(1, body.ActualWidth * PANES_SHARE / Math.Max(asked, 1));

      foreach (Part part in sides.Where(part => part.dock == PaneDock.Start))
      {
         ColumnDefinition column = column_of(part, scale);
         add_column(cards[part.id], column);
         add_column(new PaneSplitter(column, true), new ColumnDefinition { Width = GridLength.Auto });
      }

      add_column(main, new ColumnDefinition { Width = Build.share() });

      foreach (Part part in sides.Where(part => part.dock == PaneDock.End))
      {
         ColumnDefinition column = column_of(part, scale);
         add_column(new PaneSplitter(column, false), new ColumnDefinition { Width = GridLength.Auto });
         add_column(cards[part.id], column);
      }

      add_row(page, new RowDefinition { Height = Build.share() });

      foreach (Part part in open.Where(part => part.dock == PaneDock.Bottom))
      {
         double height = memory.size(part.id) ?? part.size;
         RowDefinition row = new() { Height = new GridLength(height) };
         sizes[part.id] = (height, () => row.ActualHeight);
         add_row(new PaneSplitter(row, false), new RowDefinition { Height = GridLength.Auto });
         add_row(cards[part.id], row);
      }
   }

   private ColumnDefinition column_of(Part part, double scale)
   {
      double width = (memory.size(part.id) ?? part.size) * scale;
      ColumnDefinition column = new() { Width = new GridLength(width) };
      sizes[part.id] = (width, () => column.ActualWidth);
      return column;
   }

   private void add_column(FrameworkElement child, ColumnDefinition column)
   {
      Grid.SetRow(child, 0);
      Grid.SetColumn(child, page.ColumnDefinitions.Count);
      page.ColumnDefinitions.Add(column);
      page.Children.Add(child);
   }

   private void add_row(FrameworkElement child, RowDefinition row)
   {
      Grid.SetColumn(child, 0);
      Grid.SetRow(child, body.RowDefinitions.Count);
      body.RowDefinitions.Add(row);
      body.Children.Add(child);
   }
}
