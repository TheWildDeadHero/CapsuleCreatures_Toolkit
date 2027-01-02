using Jade.App.Controls;
using Jade.App.Native;
using Jade.App.Panels;
using Jade.App.Views;
using Jade.Core.Editing;
using Jade.Core.Pages.Native;
using Jade.Core.Panels;
using Jade.Core.Worlds;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;

namespace Jade.App.Maps;

/// <summary>
/// The map editor: the maps on the left, the map and its tools in the middle, the layers and the palette on the right.
/// </summary>
internal sealed partial class MapView : UserControl
{
   private const double LIST_WIDTH = 220;
   private const double SIDE_WIDTH = 320;
   private const double OVERLAY_WIDTH = 160;
   private const double PALETTE_WIDTH = 280;
   private const int NOTICES_SHOWN = 6;

   private static readonly (MapTool tool, string label, string tip)[] tool_buttons =
   [
      (MapTool.Paint, "Paint", "Paint the chosen metatile, or attribute, along a drag"),
      (MapTool.Rectangle, "Rectangle", "Drag a rectangle"),
      (MapTool.Fill, "Fill", "Fill the area that shows the same thing on the current layer"),
      (MapTool.Clear, "Clear", "Remove the current layer's metatile; the cell stays painted on the other layers"),
      (MapTool.Erase, "Erase", "Unpaint cells on every layer: the border shows there and they are always blocked"),
      (MapTool.Pick, "Pick", "Take what a cell shows (a right click does this with every tool)"),
   ];

   private readonly bool is_native = View.is_native;
   private readonly MapTree maps = new();
   private readonly MapCanvas canvas = new();
   private readonly MapSidePane side = new();
   private readonly List<ToggleButton> tools = [];
   private readonly StackPanel tool_row = Build.row();
   private readonly ContentControl tool_options = new() { Visibility = Visibility.Collapsed };
   private readonly ComboBox overlay = new() { MinWidth = OVERLAY_WIDTH };
   private readonly CheckBox grid = new() { Content = "Grid", IsChecked = true };
   private readonly CheckBox fade = new() { Content = "Fade layers in front" };
   private readonly ComboBox zoom = new() { ItemsSource = MapCanvas.ZOOM_LEVELS.Select(z => $"{z}%").ToList() };
   private readonly TextBlock cell_info = new() { TextTrimming = TextTrimming.CharacterEllipsis };
   private readonly TextBlock summary = Build.text();
   private readonly TextBlock problem = Build.text();
   private readonly TextBlock notices = Build.text();
   private readonly List<ToggleButton> added_tools = [];
   private AddedTool? options_of;
   private FormPanel? options_form;
   private MapSession? session;
   private bool is_listening;

   /// <summary>Creates the page.</summary>
   public MapView()
   {
      foreach ((MapTool tool, string label, string tip) in tool_buttons)
      {
         ToggleButton button = make_tool(label, tip, Icons.of(tool));
         button.Click += (_, _) => choose_tool(tool);
         tools.Add(button);
      }

      problem.Foreground = (Brush)Application.Current.Resources["SystemFillColorCriticalBrush"];
      notices.Foreground = (Brush)Application.Current.Resources["SystemFillColorCautionBrush"];
      ToolTipService.SetToolTip(overlay, "What is drawn over painted cells: the attribute chosen on the attribute " +
                                         "layer, or what another part of the world shows");
      overlay.SelectionChanged += (_, _) => choose_overlay();
      zoom.SelectedIndex = MapCanvas.ZOOM_LEVELS.ToList().IndexOf(MapCanvas.DEFAULT_ZOOM);
      tool_bar = lay_out_tools();
      Content = is_native ? lay_out_map() : lay_out();

      zoom.SelectionChanged += (_, _) => canvas.zoom = MapCanvas.ZOOM_LEVELS[zoom.SelectedIndex];
      canvas.zoomed += () => zoom.SelectedIndex = MapCanvas.ZOOM_LEVELS.ToList().IndexOf(canvas.zoom);
      canvas.hovered += cell => cell_info.Text = cell is Cell under ? session?.describe(under) ?? "" : "";
      grid.Click += (_, _) => canvas.is_grid_shown = grid.IsChecked == true;
      fade.Click += (_, _) => session?.fade_front(fade.IsChecked == true);
      refresh();

      // Off screen it lets go of the session, which may live longer, and catches up when it is back.
      Loaded += (_, _) => listen();
      Unloaded += (_, _) =>
      {
         // A control that only moved in the window is loaded again before it is unloaded.
         if (!IsLoaded)
         {
            stop_listening();
         }
      };
   }

   /// <summary>The tools, for the system's own view: it has them over the page, and the panes beside it.</summary>
   public FrameworkElement tool_bar { get; }

   /// <summary>The parts that stand beside the map in the system's own view.</summary>
   public IReadOnlyList<(string id, string title, PaneDock dock, double width, FrameworkElement content)> parts =>
      ((string, string, PaneDock, double, FrameworkElement)[])
      [
         ("map/maps", "Maps", PaneDock.Start, LIST_WIDTH, maps),
         ("map/layers", "Layers", PaneDock.End, PALETTE_WIDTH, side.settings_part),
         ("map/metatiles", "Metatiles", PaneDock.End, PALETTE_WIDTH, side.palette_part),
      ];

   /// <summary>Shows a map editor's state.</summary>
   public void open(MapSession shown)
   {
      if (session == shown)
      {
         return;
      }

      stop_listening();
      session = shown;
      show_additions(shown.additions);
      session.fade_front(fade.IsChecked == true);
      listen();
   }

   private void listen()
   {
      if (session is not null && !is_listening)
      {
         is_listening = true;
         session.changed += refresh;
         session.pick_changed += refresh_pick;
         refresh();
         refresh_pick();
      }
   }

   private void stop_listening()
   {
      if (session is not null && is_listening)
      {
         is_listening = false;
         session.changed -= refresh;
         session.pick_changed -= refresh_pick;
      }
   }

   /// <summary>A tool's button: in the system's own view with an icon, as in its command bars.</summary>
   private ToggleButton make_tool(string label, string tip, string glyph)
   {
      ToggleButton button = is_native ? new ToggleButton { Content = Icons.labelled(glyph, label) }
                                      : new ToggleButton { Content = label };

      if (is_native)
      {
         Icons.make_plain_until_chosen(button);
         AutomationProperties.SetName(button, label);
      }

      ToolTipService.SetToolTip(button, tip);
      return button;
   }

   /// <summary>The tools, how the map is shown, and the settings of the tool in use.</summary>
   private StackPanel lay_out_tools()
   {
      if (!is_native)
      {
         return new StackPanel();
      }

      WrapRow rows = new();
      StackPanel view_row = Build.row(grid, fade, new TextBlock
      {
         Text = "Overlay:", VerticalAlignment = VerticalAlignment.Center,
      }, overlay, zoom);
      fill_tools();
      rows.fill((UIElement[])[tool_row, view_row], (double[])[0, 0]);
      return Build.column(rows, tool_options);
   }

   private void fill_tools()
   {
      foreach (ToggleButton button in tools)
      {
         tool_row.Children.Add(button);
      }
   }

   /// <summary>The map alone, with what is told of it below.</summary>
   private Grid lay_out_map()
   {
      return Build.rows((canvas, Build.share()), (cell_info, GridLength.Auto), (summary, GridLength.Auto),
                        (problem, GridLength.Auto), (notices, GridLength.Auto));
   }

   private Grid lay_out()
   {
      Grid page = new() { Padding = new Thickness(Build.MARGIN) };
      ColumnDefinition left = new() { Width = new GridLength(LIST_WIDTH) };
      ColumnDefinition right = new() { Width = new GridLength(SIDE_WIDTH) };

      StackPanel view_row = Build.row(grid, fade, new TextBlock
      {
         Text = "Overlay:", VerticalAlignment = VerticalAlignment.Center,
      }, overlay, zoom);

      fill_tools();
      Grid middle = Build.rows((Build.sideways(tool_row), GridLength.Auto), (tool_options, GridLength.Auto),
                               (Build.sideways(view_row), GridLength.Auto),
                               (canvas, Build.share()),
                               (cell_info, GridLength.Auto), (summary, GridLength.Auto), (problem, GridLength.Auto),
                               (notices, GridLength.Auto));

      add_column(page, left, maps);
      add_column(page, new ColumnDefinition { Width = GridLength.Auto }, new PaneSplitter(left, true));
      add_column(page, new ColumnDefinition { Width = Build.share() }, middle);
      add_column(page, new ColumnDefinition { Width = GridLength.Auto }, new PaneSplitter(right, false));
      add_column(page, right, side);
      return page;
   }

   private static void add_column(Grid grid, ColumnDefinition column, FrameworkElement child)
   {
      Grid.SetColumn(child, grid.ColumnDefinitions.Count);
      grid.ColumnDefinitions.Add(column);
      grid.Children.Add(child);
   }

   /// <summary>Shows the tools and overlays the other parts of the world add.</summary>
   private void show_additions(MapAdditions additions)
   {
      foreach (ToggleButton old in added_tools)
      {
         tool_row.Children.Remove(old);
      }

      added_tools.Clear();

      foreach (AddedTool tool in additions.tools)
      {
         ToggleButton button = make_tool(tool.label, tool.tip, Icons.ADDED_TOOL);
         button.Tag = tool;
         button.Click += (_, _) =>
         {
            session?.select_tool(tool);
            refresh_pick();
         };
         added_tools.Add(button);
         tool_row.Children.Add(button);
      }

      overlay.ItemsSource = additions.overlays.Select(o => o.title).Prepend("Attributes").ToList();
      overlay.SelectedIndex = session?.overlay is AddedOverlay shown ? additions.overlays.IndexOf(shown) + 1 : 0;
   }

   private void choose_overlay()
   {
      if (session is not null && overlay.SelectedIndex >= 0)
      {
         session.select_overlay(overlay.SelectedIndex > 0 ? session.additions.overlays[overlay.SelectedIndex - 1]
                                                          : null);
      }
   }

   /// <summary>Shows the settings of the added tool in use.</summary>
   private void show_options()
   {
      if (session?.added_tool == options_of)
      {
         return;
      }

      options_of = session?.added_tool;
      MapSession? on = session;
      bool has_options = on is not null && options_of?.options(on, () => { }) is not null;
      options_form = has_options
         ? new FormPanel(form => options_of?.options(on!, form.refresh) ?? new Column())
         : null;
      tool_options.Content = options_form is null ? null : new PanelView(options_form);
      tool_options.Visibility = has_options ? Visibility.Visible : Visibility.Collapsed;
   }

   private void choose_tool(MapTool tool)
   {
      session?.select_tool(tool);
      refresh_pick();
   }

   /// <summary>Shows everything again after a change.</summary>
   private void refresh()
   {
      maps.show(session);
      canvas.show(session);
      side.show(session);
      summary.Text = session?.summary() ?? "Open a game or a world with File > Open...";
      problem.Text = session?.error is string error ? $"Not compiling: {error}" : "";
      problem.Visibility = session?.error is null ? Visibility.Collapsed : Visibility.Visible;
      options_form?.refresh();
      notices.Text = session?.notice_text(NOTICES_SHOWN) ?? "";
      notices.Visibility = notices.Text.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
   }

   /// <summary>Shows the tool and what is painted next.</summary>
   private void refresh_pick()
   {
      MapTool current = session?.tool ?? MapTool.Paint;

      for (int i = 0; i < tools.Count; i++)
      {
         tools[i].IsChecked = session?.added_tool is null && tool_buttons[i].tool == current;
      }

      foreach (ToggleButton button in added_tools)
      {
         button.IsChecked = button.Tag == session?.added_tool;
      }

      show_options();

      side.show_pick();
      canvas.refresh_hover();
   }
}
