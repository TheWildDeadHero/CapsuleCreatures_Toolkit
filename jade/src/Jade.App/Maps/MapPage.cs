using Jade.App.Controls;
using Jade.Core.Documents;
using Jade.Core.Editing;
using Jade.Core.Worlds;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;

namespace Jade.App.Maps;

/// <summary>
/// The map editor: the maps on the left, the map and its tools in the middle, the layers and the palette on the right.
/// </summary>
internal sealed partial class MapPage : UserControl, IStudioPage
{
   private const double LIST_WIDTH = 220;
   private const double SIDE_WIDTH = 320;

   private static readonly (MapTool tool, string label, string tip)[] tool_buttons =
   [
      (MapTool.Paint, "Paint", "Paint the chosen metatile, or attribute, along a drag"),
      (MapTool.Rectangle, "Rectangle", "Drag a rectangle"),
      (MapTool.Fill, "Fill", "Fill the area that shows the same thing on the current layer"),
      (MapTool.Clear, "Clear", "Remove the current layer's metatile; the cell stays painted on the other layers"),
      (MapTool.Erase, "Erase", "Unpaint cells on every layer: the border shows there and they are always blocked"),
      (MapTool.Pick, "Pick", "Take what a cell shows (a right click does this with every tool)"),
   ];

   private readonly MapTree maps = new();
   private readonly MapCanvas canvas = new();
   private readonly MapSidePane side = new();
   private readonly List<ToggleButton> tools = [];
   private readonly CheckBox grid = new() { Content = "Grid", IsChecked = true };
   private readonly CheckBox fade = new() { Content = "Fade layers in front" };
   private readonly ComboBox zoom = new() { ItemsSource = MapCanvas.ZOOM_LEVELS.Select(z => $"{z}%").ToList() };
   private readonly TextBlock cell_info = new() { TextTrimming = TextTrimming.CharacterEllipsis };
   private readonly TextBlock summary = Build.text();
   private readonly TextBlock problem = Build.text();
   private MapSession? session;

   /// <summary>Creates the page.</summary>
   public MapPage()
   {
      foreach ((MapTool tool, string label, string tip) in tool_buttons)
      {
         ToggleButton button = new() { Content = label };
         ToolTipService.SetToolTip(button, tip);
         button.Click += (_, _) => choose_tool(tool);
         tools.Add(button);
      }

      problem.Foreground = (Brush)Application.Current.Resources["SystemFillColorCriticalBrush"];
      zoom.SelectedIndex = MapCanvas.ZOOM_LEVELS.ToList().IndexOf(MapCanvas.DEFAULT_ZOOM);
      Content = lay_out();

      zoom.SelectionChanged += (_, _) => canvas.zoom = MapCanvas.ZOOM_LEVELS[zoom.SelectedIndex];
      canvas.zoomed += () => zoom.SelectedIndex = MapCanvas.ZOOM_LEVELS.ToList().IndexOf(canvas.zoom);
      canvas.hovered += cell => cell_info.Text = cell is Cell under ? session?.describe(under) ?? "" : "";
      grid.Click += (_, _) => canvas.is_grid_shown = grid.IsChecked == true;
      fade.Click += (_, _) => session?.fade_front(fade.IsChecked == true);
      refresh();
   }

   /// <inheritdoc/>
   public event Action? changed;

   /// <inheritdoc/>
   public event Action<string>? status;

   /// <inheritdoc/>
   public string title => "World";

   /// <inheritdoc/>
   public UIElement view => this;

   /// <inheritdoc/>
   public bool dirty => session?.world.dirty == true;

   /// <inheritdoc/>
   public string? undo_label => session?.undo_target?.undo_label;

   /// <inheritdoc/>
   public string? redo_label => session?.undo_target?.redo_label;

   /// <inheritdoc/>
   public void open(World world)
   {
      session = new MapSession(world);
      session.changed += refresh;
      session.pick_changed += refresh_pick;
      session.status += message => status?.Invoke(message);
      session.fade_front(fade.IsChecked == true);
      refresh_pick();
   }

   /// <inheritdoc/>
   public void save()
   {
      session?.world.save_all();
      changed?.Invoke();
   }

   /// <inheritdoc/>
   public void undo() => session?.undo();

   /// <inheritdoc/>
   public void redo() => session?.redo();

   private Grid lay_out()
   {
      Grid page = new() { Padding = new Thickness(Build.MARGIN) };
      ColumnDefinition left = new() { Width = new GridLength(LIST_WIDTH) };
      ColumnDefinition right = new() { Width = new GridLength(SIDE_WIDTH) };

      StackPanel tool_row = Build.row([.. tools]);
      StackPanel view_row = Build.row(grid, fade, zoom);
      Grid middle = Build.rows((Build.sideways(tool_row), GridLength.Auto), (Build.sideways(view_row), GridLength.Auto),
                               (canvas, Build.share()),
                               (cell_info, GridLength.Auto), (summary, GridLength.Auto), (problem, GridLength.Auto));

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
      changed?.Invoke();
   }

   /// <summary>Shows the tool and what is painted next.</summary>
   private void refresh_pick()
   {
      MapTool current = session?.tool ?? MapTool.Paint;

      for (int i = 0; i < tools.Count; i++)
      {
         tools[i].IsChecked = tool_buttons[i].tool == current;
      }

      side.show_pick();
      canvas.refresh_hover();
   }
}
