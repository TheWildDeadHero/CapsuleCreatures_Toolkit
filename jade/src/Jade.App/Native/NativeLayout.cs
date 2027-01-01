using Jade.App.Controls;
using Jade.App.Maps;
using Jade.App.Panels;
using Jade.App.Views;
using Jade.Core.Pages;
using Jade.Core.Pages.Native;
using Jade.Core.Panels;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Panel = Jade.Core.Panels.Panel;

namespace Jade.App.Native;

/// <summary>
/// The Windows view: a title bar with a search, the commands, the navigation at the left and the page in front, each
/// as in the system's own applications.
/// </summary>
internal sealed class NativeLayout : IStudioLayout
{
   private const double LOG_HEIGHT = 220;
   private const string LOG = "build_log";
   private const string VIEW_MENU = "View";

   private readonly Studio studio;
   private readonly PaneMemory memory;
   private readonly Action<StudioView> choose;
   private readonly TitleBar title = new() { IsPaneToggleButtonVisible = true, IsBackButtonVisible = true };
   private readonly CommandRow commands;
   private readonly NavigationList navigation;
   private readonly TextBlock status = new() { TextTrimming = TextTrimming.CharacterEllipsis };
   private readonly ContentControl front = filling();
   private readonly Grid work = new();
   private readonly Grid root;
   private readonly MapView map = new();

   private PageFrame? frame;
   private (Place place, Panel panel)? framed;
   private Panel? listened;
   private PaneCard? log_card;
   private RowDefinition? log_row;
   private bool is_settings;
   private bool is_waiting;
   private bool is_gone;

   /// <summary>Creates it.</summary>
   /// <param name="studio">The Studio.</param>
   /// <param name="choose">Changes the view.</param>
   public NativeLayout(Studio studio, Action<StudioView> choose)
   {
      this.studio = studio;
      this.choose = choose;
      memory = new PaneMemory(studio.settings);
      commands = new CommandRow(studio, menus);
      navigation = new NavigationList(studio, show_settings, go_to);
      navigation.view.Content = work;
      work.RowDefinitions.Add(new RowDefinition { Height = Build.share() });
      work.Children.Add(front);
      Looks.apply(status, TextStyle.Muted);

      title.Content = new SearchField(studio).box;
      title.BackRequested += (_, _) => go_back();
      title.PaneToggleRequested += (_, _) => navigation.view.IsPaneOpen = !navigation.view.IsPaneOpen;
      root = Build.rows((title, GridLength.Auto), (commands.bar, GridLength.Auto), (navigation.view, Build.share()),
                        (status, GridLength.Auto));
      root.RowSpacing = 0;
      status.Margin = new Thickness(Build.MARGIN, Build.SPACING / 2, Build.MARGIN, Build.SPACING / 2);
   }

   /// <inheritdoc/>
   public FrameworkElement element => root;

   /// <inheritdoc/>
   public UIElement? title_bar => title;

   /// <inheritdoc/>
   public void show_status(string message) => status.Text = message;

   /// <inheritdoc/>
   public void refresh() => show_soon();

   /// <inheritdoc/>
   public void show_settings()
   {
      is_settings = true;
      show_soon();
   }

   /// <inheritdoc/>
   public void leave()
   {
      is_gone = true;
      frame?.remember_sizes();
      remember_log();
      listen_to(null);
   }

   private static ContentControl filling()
   {
      return new ContentControl
      {
         HorizontalContentAlignment = HorizontalAlignment.Stretch,
         VerticalContentAlignment = VerticalAlignment.Stretch,
      };
   }

   // -- where the user is -----------------------------------------------------------------------------------------

   private void go_to(Place place)
   {
      is_settings = false;
      studio.go_to(place);
      show_soon();
   }

   private void go_back()
   {
      if (is_settings)
      {
         is_settings = false;
         show_soon();
      }
      else
      {
         studio.go_back();
      }
   }

   private IReadOnlyList<Menu> menus()
   {
      // The panes are the window's, so their menu is added here.
      return studio.native_menus.Select(menu => menu.title != VIEW_MENU ? menu : menu with
      {
         entries = (MenuEntry[])
         [
            .. menu.entries,
            new MenuEntry(),
            new MenuEntry("Panes")
            {
               entries = is_settings ? [] : frame?.pane_entries ?? [],
               enabled = !is_settings && frame?.pane_entries.Count > 0,
            },
         ],
      }).ToList();
   }

   // -- what is shown ---------------------------------------------------------------------------------------------

   /// <summary>Several changes in a row, as one action makes them, are shown once.</summary>
   private void show_soon()
   {
      if (!is_waiting)
      {
         is_waiting = root.DispatcherQueue.TryEnqueue(DispatcherQueuePriority.High, show);
      }
   }

   private void show()
   {
      is_waiting = false;

      if (is_gone)
      {
         return;
      }

      studio.note_place();

      // Another page came to the front, so the settings are done with.
      (Place, Panel) wanted = (studio.place, studio.front_panel);

      if (is_settings && framed is not null && framed != wanted)
      {
         is_settings = false;
      }

      show_front(wanted);
      show_log();
      navigation.refresh(is_settings);
      commands.refresh();
      title.IsBackButtonEnabled = is_settings || studio.can_go_back;
      title.Title = Studio.NAME;
      title.Subtitle = studio.game_title;
   }

   private void show_front((Place place, Panel panel) wanted)
   {
      if (is_settings)
      {
         if (front.Content is not SettingsPage)
         {
            frame?.remember_sizes();
            front.Content = new SettingsPage(choose);
         }

         framed ??= wanted;
         return;
      }

      if (frame is null || framed != wanted)
      {
         frame?.remember_sizes();
         frame?.release();
         framed = wanted;
         frame = new PageFrame(memory, map);
         frame.panes_changed += commands.refresh;
         listen_to(wanted.panel);
      }

      frame.show(studio.place_title, studio.front_layout(), studio.front_remarks);

      if (!ReferenceEquals(front.Content, frame))
      {
         front.Content = frame;
      }
   }

   private void listen_to(Panel? panel)
   {
      if (listened is not null)
      {
         listened.changed -= show_soon;
      }

      listened = panel;

      if (listened is not null)
      {
         listened.changed += show_soon;
      }
   }

   /// <summary>Shows the build's log below the page, or takes it away.</summary>
   private void show_log()
   {
      if (studio.shown_log is not Panel log)
      {
         if (log_card is not null)
         {
            remember_log();
            work.Children.Clear();
            work.Children.Add(front);
            work.RowDefinitions.Clear();
            work.RowDefinitions.Add(new RowDefinition { Height = Build.share() });
            log_card = null;
            log_row = null;
         }

         return;
      }

      if (log_card is not null)
      {
         return;
      }

      log_row = new RowDefinition { Height = new GridLength(memory.size(LOG) ?? LOG_HEIGHT) };
      log_card = new PaneCard(studio.hide_log) { Margin = new Thickness(Build.MARGIN, 0, Build.MARGIN, 0) };
      log_card.show(log.title, new PanelView(log));
      PaneSplitter splitter = new(log_row, false);
      work.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
      work.RowDefinitions.Add(log_row);
      Grid.SetRow(splitter, 1);
      Grid.SetRow(log_card, 2);
      work.Children.Add(splitter);
      work.Children.Add(log_card);
   }

   private void remember_log()
   {
      if (log_row is { ActualHeight: > 0 } row)
      {
         memory.resize(LOG, row.ActualHeight);
      }
   }
}
