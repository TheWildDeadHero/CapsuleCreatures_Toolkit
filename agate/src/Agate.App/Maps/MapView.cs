using Agate.App.Classic;
using Agate.App.Controls;
using Agate.App.Native;
using Agate.App.Panels;
using Agate.Painting;
using Jade.Core.Documents;
using Jade.Core.Editing;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Agate.App.Maps;

/// <summary>
/// The map editor: the maps on the left, the map and its tools in the middle, the layers and the palette on the right.
/// In the Windows view it is the middle alone, and the others are panes of the page around it.
/// </summary>
internal sealed class MapView : Window
{
   private const int NARROWEST_PANE = 170;
   private const int WIDEST_PANE = 600;
   private const int NARROWEST_MAP = 200;
   private const int ZOOM_WIDTH = 62;
   private const int OVERLAY_WIDTH = 120;
   private const int NOTICES_SHOWN = 6;

   /// <summary>The settings of a tool take at most this part of the height.</summary>
   private const int OPTIONS_PART = 3;

   /// <summary>Height of the tabs above the palette.</summary>
   private const int SETTINGS_HEIGHT = 262;

   private const string MAPS = "map/maps";
   private const string LAYERS = "map/layers";
   private const string METATILES = "map/metatiles";

   /// <summary>Space beside the text of a tool, and of a check box.</summary>
   private const int TOOL_EDGES = 14;
   private const int CHECK_EDGES = 22;

   private static readonly (MapTool tool, string label, string tip)[] tool_buttons =
   [
      (MapTool.Paint, "Paint", "Paint the chosen metatile, or attribute, along a drag"),
      (MapTool.Rectangle, "Rectangle", "Drag a rectangle"),
      (MapTool.Fill, "Fill", "Fill the area that shows the same thing on the current layer"),
      (MapTool.Clear, "Clear", "Remove the current layer's metatile; the cell stays painted on the other layers"),
      (MapTool.Erase, "Erase", "Unpaint cells on every layer: the border shows there and they are always blocked"),
      (MapTool.Pick, "Pick", "Take what a cell shows (a right click does this with every tool)"),
   ];

   private readonly MapTree maps;
   private readonly MapCanvas canvas;
   private readonly MapSettingsPane settings;
   private readonly PalettePane palette;

   /// <summary>The tools, as the buttons of a bar in the Windows view and else as buttons of their own.</summary>
   private readonly ToolBar? tool_bar;
   private readonly List<CheckBox> tools = [];
   private readonly List<(CheckBox button, AddedTool tool)> added_tools = [];
   private readonly Tips tips;
   private readonly CheckBox grid;
   private readonly CheckBox fade;
   private readonly Controls.Label overlay_label;
   private readonly ComboBox overlay;
   private readonly ComboBox zoom;
   private readonly Controls.Label cell_info;
   private readonly Controls.Label summary;
   private readonly Controls.Label problem;
   private readonly Controls.Label notices;

   /// <summary>The settings of the added tool in use.</summary>
   private AddedTool? options_of;
   private FormPanel? options_form;
   private PanelView? options;
   private int left_width = 190;
   private int right_width = 270;

   /// <summary>The pane being resized with the mouse: -1 left, 1 right, 0 none.</summary>
   private int resized;

   /// <summary>Creates the editor.</summary>
   /// <param name="parent">The window it is in.</param>
   /// <param name="pane_of">Gives the windows its panes are made in, for the Windows view; null: they are beside
   /// the map.</param>
   public MapView(Element parent, Func<string, Element>? pane_of = null) : base(parent)
   {
      bool is_native = pane_of is not null;
      tips = new Tips(this);
      maps = new MapTree(pane_of?.Invoke(MAPS) ?? this, tips, is_native);
      tool_bar = is_native ? new ToolBar(this, true) : null;

      foreach ((MapTool tool, string label, string tip) in is_native ? [] : tool_buttons)
      {
         CheckBox button = new(this, label, () => choose_tool(tool), true);
         tips.add(button, tip);
         tools.Add(button);
      }

      grid = new CheckBox(this, "Grid", () => canvas!.is_grid_shown = grid!.is_checked) { is_checked = true };
      fade = new CheckBox(this, "Fade layers in front", () => session?.fade_front(fade!.is_checked));
      overlay_label = new Controls.Label(this, "Overlay:");
      overlay = new ComboBox(this, ["Attributes"]);
      zoom = new ComboBox(this, MapCanvas.ZOOM_LEVELS.Select(z => $"{z}%").ToList());
      canvas = new MapCanvas(this);
      cell_info = new Controls.Label(this);
      summary = new Controls.Label(this, "", true);
      problem = new Controls.Label(this, "", true, LabelLook.Error);
      notices = new Controls.Label(this, "", true, LabelLook.Warning);
      settings = new MapSettingsPane(pane_of?.Invoke(LAYERS) ?? this, tips);
      palette = new PalettePane(pane_of?.Invoke(METATILES) ?? this, tips);
      tips.add(zoom, "Zoom (also Ctrl and the mouse wheel)");

      tips.add(overlay, "What is drawn over painted cells: the attribute chosen on the attribute layer, or what " +
                        "another part of the world shows");

      show_zoom();
      overlay.changed += choose_overlay;
      zoom.changed += () => canvas.zoom = MapCanvas.ZOOM_LEVELS[zoom.selected];
      canvas.zoomed += show_zoom;
      canvas.hovered += cell => describe(cell is Cell under ? session?.describe(under) ?? "" : "");

      if (is_native)
      {
         // These are buttons of the bar, and the status bar tells of the cell.
         grid.show(false);
         fade.show(false);
         cell_info.show(false);
      }

      refresh();
   }

   /// <summary>Raised with what the cell under the mouse holds.</summary>
   public event Action<string>? described;

   /// <summary>The world shown, or null.</summary>
   public MapSession? session { get; private set; }

   /// <summary>The panes beside the map in the Windows view.</summary>
   public IReadOnlyList<DockPart> parts =>
   [
      new DockPart(MAPS, "Maps", new DockPane(DockSide.Left, left_width), maps),
      new DockPart(LAYERS, "Layers and border", new DockPane(DockSide.Right, right_width, height: SETTINGS_HEIGHT),
                   settings),
      new DockPart(METATILES, "Metatiles", new DockPane(DockSide.Right, right_width, true), palette),
   ];

   /// <summary>Shows another world, or none.</summary>
   public void open(MapSession? wanted)
   {
      if (session is not null)
      {
         session.changed -= refresh;
         session.pick_changed -= refresh_pick;
      }

      session = wanted;

      if (session is not null)
      {
         session.changed += refresh;
         session.pick_changed += refresh_pick;
         session.fade_front(fade.is_checked);
      }

      show_additions();
      refresh();
      refresh_pick();
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      PixelRect space = new(0, 0, w, h);

      if (tool_bar is null)
      {
         arrange_panes(ref space);
      }

      arrange_tools(ref space);
      notices.place(notices.is_visible ? take_text(ref space, notices) : default);
      problem.place(problem.is_visible ? take_text(ref space, problem) : default);
      summary.place(take_text(ref space, summary));

      if (cell_info.is_visible)
      {
         cell_info.place(Metrics.take_bottom(ref space, Metrics.LINE));
      }

      canvas.place(space);
   }

   private void arrange_panes(ref PixelRect space)
   {
      int widest = Math.Max(NARROWEST_PANE, (space.w - NARROWEST_MAP) / 2);
      int left = Math.Min(left_width, widest);
      int right = Math.Min(right_width, widest);

      maps.place(Metrics.take_left(ref space, left));
      PixelRect column = new(space.right - right, space.y, right, space.h);
      settings.place(Metrics.take_top(ref column, SETTINGS_HEIGHT));
      palette.place(column);
      space = space with { w = Math.Max(0, space.w - right - Metrics.SPACING) };
   }

   /// <inheritdoc/>
   protected override nint? on_message(uint message, nint w, nint l)
   {
      switch (message)
      {
         case WindowMessage.SET_CURSOR when w == handle && splitter_at(mouse_x()) != 0:
            Win32.SetCursor(Win32.LoadCursorW(0, InputCode.CURSOR_SIZE_ACROSS));
            return 1;

         case WindowMessage.LEFT_DOWN when splitter_at(low(l)) != 0:
            resized = splitter_at(low(l));
            Win32.SetCapture(handle);
            return 0;

         case WindowMessage.MOUSE_MOVE when resized != 0:
            resize_pane(low(l));
            return 0;

         case WindowMessage.LEFT_UP:
            Win32.ReleaseCapture();
            return 0;

         case WindowMessage.CAPTURE_CHANGED:
            resized = 0;
            return 0;

         default:
            return null;
      }
   }

   private void describe(string cell)
   {
      cell_info.text = cell;
      described?.Invoke(cell);
   }

   private static int width_of(Element element, int edges) => Fonts.measure(element.text).w + edges;

   /// <summary>Takes the room a text needs off the bottom.</summary>
   private static PixelRect take_text(ref PixelRect space, Controls.Label label)
   {
      return Metrics.take_bottom(ref space, Fonts.measure(label.text, FontKind.Plain, Math.Max(1, space.w)).h);
   }

   /// <summary>Places the tools in as many rows as they need.</summary>
   private void arrange_tools(ref PixelRect space)
   {
      List<(Element element, int width)> row = tools.Select(t => ((Element)t, width_of(t, TOOL_EDGES))).ToList();

      if (tool_bar is not null)
      {
         row.Add((tool_bar, tool_bar.wanted_width));
      }

      row.AddRange(added_tools.Select(t => ((Element)t.button, width_of(t.button, TOOL_EDGES))));

      if (options is null)
      {
         row.AddRange(view_choices());
         place_in_rows(row, ref space);
         return;
      }

      // The settings of a tool are right below the tools.
      place_in_rows(row, ref space);
      options.place(Metrics.take_top(ref space, options_height(space)));
      place_in_rows(view_choices(), ref space);
   }

   private IReadOnlyList<(Element element, int width)> view_choices()
   {
      return
      [
         .. tool_bar is null
            ? new (Element, int)[] { (grid, width_of(grid, CHECK_EDGES)), (fade, width_of(fade, CHECK_EDGES)) }
            : [],
         (overlay_label, width_of(overlay_label, 0)), (overlay, OVERLAY_WIDTH), (zoom, ZOOM_WIDTH),
      ];
   }

   private int options_height(PixelRect space)
   {
      return Math.Min(options!.wanted_height(Math.Max(1, space.w)), space.h / OPTIONS_PART);
   }

   private static void place_in_rows(IReadOnlyList<(Element element, int width)> row, ref PixelRect space)
   {
      PixelRect line = Metrics.take_top(ref space);
      int x = line.x;

      foreach ((Element element, int width) in row)
      {
         if (x > line.x && x + width > line.right)
         {
            line = Metrics.take_top(ref space);
            x = line.x;
         }

         element.place(line with { x = x, w = width });
         x += width + Metrics.SPACING;
      }
   }

   /// <summary>The pane whose edge is at a place: -1 left, 1 right, 0 none.</summary>
   private int splitter_at(int x)
   {
      if (tool_bar is not null)
      {
         return 0;
      }

      (int w, _) = inner_size;
      int widest = Math.Max(NARROWEST_PANE, (w - NARROWEST_MAP) / 2);
      int left_edge = Math.Min(left_width, widest);
      int right_edge = w - Math.Min(right_width, widest);
      return x >= left_edge && x < left_edge + Metrics.SPACING ? -1
             : x >= right_edge - Metrics.SPACING && x < right_edge ? 1 : 0;
   }

   private int mouse_x()
   {
      Win32.GetCursorPos(out Point at);
      Win32.ScreenToClient(handle, ref at);
      return at.x;
   }

   private void resize_pane(int x)
   {
      (int w, int h) = inner_size;

      if (resized < 0)
      {
         left_width = Math.Clamp(x, NARROWEST_PANE, WIDEST_PANE);
      }
      else
      {
         right_width = Math.Clamp(w - x, NARROWEST_PANE, WIDEST_PANE);
      }

      arrange(w, h);
   }

   private void show_zoom() => zoom.selected = Array.IndexOf(MapCanvas.ZOOM_LEVELS, canvas.zoom);

   /// <summary>Shows the tools and overlays the other parts of the world add.</summary>
   private void show_additions()
   {
      foreach ((CheckBox button, _) in added_tools)
      {
         tips.set(button.handle, null);
         button.destroy();
      }

      added_tools.Clear();

      foreach (AddedTool tool in session?.additions.tools ?? [])
      {
         CheckBox button = new(this, tool.label, () =>
         {
            session?.select_tool(tool);
            refresh_pick();
         }, true);
         tips.add(button, tool.tip);
         added_tools.Add((button, tool));
      }

      List<AddedOverlay> overlays = session?.additions.overlays ?? [];
      overlay.choices = overlays.Select(o => o.title).Prepend("Attributes").ToList();
      overlay.selected = session?.overlay is AddedOverlay shown ? overlays.IndexOf(shown) + 1 : 0;
      order_controls();
      arrange_again();
   }

   /// <summary>Has the Tab key go the way the eye does.</summary>
   private void order_controls()
   {
      Element[] bar = tool_bar is null ? [] : [tool_bar];
      Element[] before = tool_bar is null ? [maps] : [];
      Element[] after = tool_bar is null ? [settings, palette] : [];
      stack([
         .. before, .. bar, .. tools, .. added_tools.Select(t => t.button),
         .. options is null ? Array.Empty<Element>() : [options],
         grid, fade, overlay_label, overlay, zoom, canvas, cell_info, summary, problem, notices, .. after,
      ]);
   }

   private void arrange_again()
   {
      int before = moves;
      (int w, int h) = inner_size;
      arrange(w, h);
      redraw_moved(before);
   }

   private void choose_overlay()
   {
      if (session is not null && overlay.selected >= 0)
      {
         session.select_overlay(overlay.selected > 0 ? session.additions.overlays[overlay.selected - 1] : null);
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
      options?.let_go();
      options?.destroy();
      options = null;
      options_form = null;

      if (session is MapSession on && options_of is AddedTool tool && tool.options(on, () => { }) is not null)
      {
         options_form = new FormPanel(form => tool.options(on, form.refresh) ?? new Column());
         options = new PanelView(this, options_form);
         options.updated += arrange_again;
      }

      order_controls();
      arrange_again();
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
      settings.show(session);
      palette.show(session);
      string old_texts = summary.text + problem.text + notices.text;
      summary.text = session?.summary() ?? "";
      problem.text = session?.error is string error ? $"Not compiling: {error}" : "";
      problem.show(session?.error is not null);
      notices.text = session?.notice_text(NOTICES_SHOWN) ?? "";
      notices.show(notices.text.Length > 0);
      options_form?.refresh();

      // Other texts may need more or less room.
      if (summary.text + problem.text + notices.text != old_texts)
      {
         arrange_again();
      }
   }

   /// <summary>Shows the tool and what is painted next.</summary>
   private void refresh_pick()
   {
      MapTool current = session?.tool ?? MapTool.Paint;

      for (int i = 0; i < tools.Count; i++)
      {
         tools[i].is_checked = session?.added_tool is null && tool_buttons[i].tool == current;
      }

      show_tool_bar();

      foreach ((CheckBox button, AddedTool tool) in added_tools)
      {
         button.is_checked = tool == session?.added_tool;
      }

      show_options();
      settings.show_pick();
      palette.show_pick();
      canvas.refresh_hover();
   }

   /// <summary>Shows the tools, and how the map is shown, in the bar.</summary>
   private void show_tool_bar()
   {
      MapTool? current = session?.added_tool is null ? session?.tool : null;
      tool_bar?.show(
      [
         .. tool_buttons.Select(button => new ToolItem(Icons.of(button.tool), $"{button.label}: {button.tip}",
                                                       () => choose_tool(button.tool))
         {
            is_pushed = button.tool == current,
         }),
         null,
         new ToolItem(Glyph.Grid, "Grid: lines between the cells", () => turn(grid)) { is_pushed = grid.is_checked },
         new ToolItem(Glyph.Fade, "Fade: layers in front of the current one are faint", () => turn(fade))
         {
            is_pushed = fade.is_checked,
         },
      ]);
   }

   /// <summary>Ticks a box that is not on the screen, or takes the tick away.</summary>
   private void turn(CheckBox box)
   {
      box.is_checked = !box.is_checked;
      box.on_command(ButtonCode.CLICKED);
      show_tool_bar();
   }
}
