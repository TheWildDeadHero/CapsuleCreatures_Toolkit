using Agate.App.Controls;
using Agate.App.Native;
using Agate.App.Panels;
using Agate.App.Views;
using Agate.Painting;
using Jade.Core.Pages;
using Jade.Core.Pages.Builds;
using Jade.Core.Pages.Native;
using Jade.Core.Panels;
using Button = Jade.Core.Panels.Button;
using Menu = Jade.Core.Panels.Menu;

namespace Agate.App.Classic;

/// <summary>
/// The Windows view: a toolbar below the menus, the tree of pages at the left, the page in front with its panes, and
/// the status bar, each as in the programs that come with Windows.
/// </summary>
internal sealed class ClassicLayout : StudioLayout
{
   private const int TREE_WIDTH = 190;
   private const int LOG_HEIGHT = 200;

   private const string TREE = "pages";
   private const string LOG = "build_log";
   private const string TOOLS = "toolbar";
   private const string STATUS = "status_bar";

   private const string VIEW_MENU = "View";
   private const string FILE_MENU = "File";
   private const string HELP_MENU = "Help";
   private const string OPEN_KEYS = "Ctrl+O";
   private const string SETTINGS_KEYS = "Ctrl+,";

   private readonly Studio studio;
   private readonly PaneMemory memory;
   private readonly ToolBar tools;
   private readonly DockArea dock;
   private readonly PageTree pages;
   private readonly StatusBar status;

   private PageFrame? frame;
   private (Place place, Panel panel)? framed;
   private PanelView? log;
   private Panel? logged;
   private string help = "";
   private bool is_waiting;
   private bool is_showing;
   private bool is_gone;

   /// <summary>Creates it.</summary>
   public ClassicLayout(Element parent, Studio studio) : base(parent)
   {
      this.studio = studio;
      memory = new PaneMemory(studio.settings);
      tools = new ToolBar(this);
      dock = new DockArea(this, memory);
      status = new StatusBar(this, true);
      pages = new PageTree(dock.card_of(TREE), studio);
      dock.panes_changed += tell_menus;
      stack([tools, dock, status]);
      tools.show(memory.is_open(TOOLS));
      status.show(memory.is_open(STATUS));
      show_page();
   }

   /// <inheritdoc/>
   public override IReadOnlyList<Menu> menus => studio.native_menus.SelectMany(arranged).ToList();

   /// <inheritdoc/>
   public override void refresh() => show_soon();

   /// <inheritdoc/>
   public override void show_status(string message) => status.text = message;

   /// <inheritdoc/>
   public override void leave()
   {
      is_gone = true;
      listen_to(null);
      frame?.let_go();
      log?.let_go();
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      PixelRect space = new PixelRect(0, 0, w, h);

      if (tools.is_visible)
      {
         const int ABOVE = 1;
         space = space with { y = ABOVE, h = h - ABOVE };
         tools.place(Metrics.take_top(ref space, ToolBar.HEIGHT) with { x = Metrics.SPACING });
      }
      else
      {
         space = space with { y = Metrics.SPACING, h = h - Metrics.SPACING };
      }

      if (status.is_visible)
      {
         status.place(Metrics.take_bottom(ref space, StatusBar.HEIGHT));
      }
      else
      {
         space = space with { h = space.h - Metrics.SPACING };
      }

      dock.place(space with { x = Metrics.SPACING, w = Math.Max(0, w - Metrics.SPACING - Metrics.SPACING) });
   }

   // -- what is shown ---------------------------------------------------------------------------------------------

   /// <summary>Several changes in a row, as one action makes them, are shown once.</summary>
   private void show_soon()
   {
      if (!is_waiting)
      {
         is_waiting = true;
         MessageLoop.later(show_waiting);
      }
   }

   private void show_waiting()
   {
      // A control that goes may still hand in what was typed, in the middle of showing: that is shown after it.
      if (is_waiting && !is_gone && !is_showing)
      {
         show_page();

         if (is_waiting)
         {
            MessageLoop.later(show_waiting);
         }
      }
   }

   /// <summary>Shows what waits while a control of the page still handles what the user did. The control has to stay,
   /// so another page waits on.</summary>
   private void catch_up()
   {
      if (framed == (studio.place, studio.front_panel))
      {
         show_waiting();
      }
   }

   private void show_page()
   {
      is_waiting = false;
      is_showing = true;

      try
      {
         studio.note_place();
         PageLayout layout = studio.front_layout();
         help = layout.help;
         show_front(layout);
         pages.refresh();
      }
      finally
      {
         is_showing = false;
      }

      show_tools();
      tell_menus();
   }

   private void show_front(PageLayout layout)
   {
      (Place, Panel) wanted = (studio.place, studio.front_panel);
      PageFrame? old = frame;

      if (frame is null || framed != wanted)
      {
         framed = wanted;
         PageFrame made = new(dock, memory, catch_up);
         made.panes_changed += tell_menus;
         made.details_changed += () => status.details = made.details;
         frame = made;
         listen_to(studio.front_panel);

         // Nobody has to watch the controls change places one by one.
         dock.freeze(true);
      }

      frame.show(layout, studio.front_remarks);
      dock.show(frame, outer_parts());

      if (old != frame)
      {
         old?.let_go();
         old?.destroy();
         dock.freeze(false);
      }
   }

   private List<DockPart> outer_parts()
   {
      List<DockPart> parts = [];

      if (!studio.is_at_start)
      {
         parts.Add(new DockPart(TREE, "Pages", new DockPane(DockSide.Left, TREE_WIDTH), pages.tree));
      }

      if (studio.shown_log != logged)
      {
         log?.let_go();
         log?.destroy();
         logged = studio.shown_log;
         log = logged is null ? null : new PanelView(dock.card_of(LOG), logged);
      }

      if (log is not null)
      {
         parts.Add(new DockPart(LOG, logged!.title, new DockPane(DockSide.Bottom, LOG_HEIGHT), log)
         {
            close = studio.hide_log,
         });
      }

      return parts;
   }

   private void listen_to(Panel? panel)
   {
      if (framed_panel is not null)
      {
         framed_panel.changed -= show_soon;
      }

      framed_panel = panel;

      if (framed_panel is not null)
      {
         framed_panel.changed += show_soon;
      }
   }

   private Panel? framed_panel;

   // -- the toolbar -----------------------------------------------------------------------------------------------

   private void show_tools()
   {
      IReadOnlyList<(ActionRole role, MenuEntry entry)> quick = studio.quick_commands;
      BuildControls builds = studio.build_controls;
      tools.show(
      [
         new ToolItem(Glyph.Back, "Back (Alt+Left)", studio.go_back) { is_enabled = studio.can_go_back },
         new ToolItem(Glyph.Forward, "Forward (Alt+Right)", studio.go_forward) { is_enabled = studio.can_go_forward },
         null,
         new ToolItem(Glyph.Open, $"Open a game ({OPEN_KEYS})", open_game),
         .. quick.Select((command, i) => new ToolItem(
            Icons.of(command.role), $"{command.entry.label} ({command.entry.shortcut})", () => run_quick(i))
         {
            is_enabled = command.entry.enabled,
         }),
         null,
         list_item(Glyph.Build, builds.type, controls => controls.type),
         list_item(Glyph.Target, builds.target, controls => controls.target),
         build_item(Glyph.Run, builds.start, controls => controls.start),
         build_item(Glyph.Stop, builds.stop, controls => controls.stop),
         null,
         new ToolItem(Glyph.Find, "Go to a page or command (Ctrl+E)", go_to),
         new ToolItem(Glyph.Help, "About this page (F1)", show_help) { is_enabled = help.Length > 0 },
      ]);
   }

   private ToolItem build_item(Glyph glyph, Button button, Func<BuildControls, Button> read)
   {
      return new ToolItem(glyph, $"{button.label}: {button.tip}", () => press(read(studio.build_controls)))
      {
         is_enabled = button.enabled,
      };
   }

   /// <summary>A list as a button that shows what is chosen and drops down the others.</summary>
   private ToolItem list_item(Glyph glyph, Choice list, Func<BuildControls, Choice> read)
   {
      return new ToolItem(glyph, list.tip ?? "", null)
      {
         label = list.options[list.selected], is_enabled = list.enabled,
         open = place => Controls.Menu.of(entries_of(read(studio.build_controls))).pop_up(place),
      };
   }

   private static List<MenuEntry> entries_of(Choice list)
   {
      return list.options.Select((option, i) => new MenuEntry(option, () => list.select(i))
      {
         ticked = i == list.selected,
      }).ToList();
   }

   private static void press(Button button)
   {
      if (button.enabled)
      {
         button.click();
      }
   }

   private void run_quick(int index)
   {
      if (studio.quick_commands[index].entry is { enabled: true } entry)
      {
         entry.click?.Invoke();
      }
   }

   private void open_game()
   {
      studio.native_menus[0].entries.FirstOrDefault(entry => entry.shortcut == OPEN_KEYS)?.click?.Invoke();
   }

   // -- the menus -------------------------------------------------------------------------------------------------

   /// <summary>A menu of the Studio with what is this window's own. The settings are where Windows programs have them.
   /// </summary>
   private IEnumerable<Menu> arranged(Menu menu)
   {
      switch (menu.title)
      {
         case FILE_MENU:
            int settings = menu.entries.ToList().FindIndex(entry => entry.shortcut == SETTINGS_KEYS);

            // The line after them goes too.
            yield return menu with { entries = [.. menu.entries.Where((_, i) => i != settings && i != settings + 1)] };
            break;

         case VIEW_MENU:
            yield return menu with { entries = [.. view_entries(), .. menu.entries] };
            break;

         case HELP_MENU:
            yield return new Menu("Tools", [options_entry]);
            yield return menu with
            {
               entries =
               [
                  new MenuEntry("About this page", show_help) { shortcut = "F1", enabled = help.Length > 0 },
                  new MenuEntry(), .. menu.entries,
               ],
            };
            break;

         default:
            yield return menu;
            break;
      }
   }

   private MenuEntry options_entry
   {
      get
      {
         MenuEntry settings = studio.native_menus[0].entries.First(entry => entry.shortcut == SETTINGS_KEYS);
         return settings with { label = "Options..." };
      }
   }

   private IEnumerable<MenuEntry> view_entries()
   {
      List<MenuEntry> panes = [.. dock.pane_entries, .. frame?.pane_entries ?? []];
      yield return new MenuEntry("Toolbar", () => toggle(TOOLS, tools)) { ticked = tools.is_visible };
      yield return new MenuEntry("Status bar", () => toggle(STATUS, status)) { ticked = status.is_visible };
      yield return new MenuEntry("Panes") { entries = panes, enabled = panes.Count > 0 };
      yield return new MenuEntry();
      yield return new MenuEntry("Go to...", go_to) { shortcut = "Ctrl+E" };
   }

   private void toggle(string name, Element bar)
   {
      memory.toggle(name);
      bar.show(memory.is_open(name));
      (int w, int h) = inner_size;
      arrange(w, h);
      tell_menus();
   }

   private void go_to()
   {
      // A command may open a dialog of its own, so this one has to be gone.
      GoToDialog.ask(studio.find)?.run();
   }

   private void show_help()
   {
      if (help.Length > 0)
      {
         Dialogs.tell(studio.place_title, help);
      }
   }
}
