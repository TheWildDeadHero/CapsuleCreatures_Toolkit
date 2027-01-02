using Jade.App.Native;
using Jade.App.Panels;
using Jade.App.Views;
using Jade.Core.Pages;
using Jade.Core.Pages.Native;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Graphics;

namespace Jade.App;

/// <summary>The Studio window: the Studio in the view the user chose, or the choice before the first use.</summary>
internal sealed partial class MainWindow : Window
{
   /// <summary>Size the window opens at, where the screen has room for it.</summary>
   private const double START_WIDTH = 1500;
   private const double START_HEIGHT = 900;

   /// <summary>Smallest size at which the tools, both panes and a useful part of the map fit.</summary>
   private const double SMALLEST_WIDTH = 960;
   private const double SMALLEST_HEIGHT = 640;

   private readonly Studio studio = new(UserSettings.of_user);
   private readonly Grid root = new();
   private IStudioLayout? layout;

   /// <summary>The file to open once the view is chosen.</summary>
   private string? waiting_file;

   /// <summary>Set once the user agreed to close, so the question is not asked again.</summary>
   private bool closing;

   /// <summary>Creates the window.</summary>
   public MainWindow()
   {
      Content = root;
      SystemBackdrop = new MicaBackdrop();

      studio.host = new WindowHost(this, root);
      studio.changed += refresh;
      studio.status += message => layout?.show_status(message);
      studio.quit_asked += () => _ = close();
      studio.settings_asked += () => layout?.show_settings();
      AppWindow.Closing += ask_before_closing;

      // The screen's scale is known once the content is loaded.
      root.Loaded += (_, _) => fit_to_screen(root.XamlRoot.RasterizationScale);

      if (StudioViews.chosen(studio.settings, View.APPLICATION) is StudioView chosen)
      {
         show_view(chosen);
      }
      else
      {
         root.Children.Add(new WelcomePage(choose_view));
      }

      refresh();
   }

   /// <summary>Opens a game (reference/project.json) or a world (world.json), after the first choice of the view.
   /// </summary>
   public void open(string path)
   {
      if (layout is null)
      {
         waiting_file = path;
      }
      else
      {
         _ = studio.open(path);
      }
   }

   /// <summary>Remembers the view the user chose and shows it. What is open stays as it is.</summary>
   private void choose_view(StudioView view)
   {
      StudioViews.choose(studio.settings, View.APPLICATION, view);
      show_view(view);

      if (waiting_file is string path)
      {
         waiting_file = null;
         open(path);
      }
   }

   private void show_view(StudioView view)
   {
      layout?.leave();
      View.current = view;
      layout = view == StudioView.Native ? new NativeLayout(studio, choose_view)
                                         : new PythonLayout(studio, choose_view);
      root.Children.Clear();
      root.Children.Add(layout.element);
      ExtendsContentIntoTitleBar = layout.title_bar is not null;
      SetTitleBar(layout.title_bar);
      refresh();
   }

   /// <summary>Gives the window its starting and smallest size, both no larger than the screen's free area.</summary>
   /// <param name="scale">Screen pixels per layout unit.</param>
   private void fit_to_screen(double scale)
   {
      RectInt32 free = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Nearest).WorkArea;
      int width_for(double units) => Math.Min((int)(units * scale), free.Width);
      int height_for(double units) => Math.Min((int)(units * scale), free.Height);

      if (AppWindow.Presenter is OverlappedPresenter presenter)
      {
         presenter.PreferredMinimumWidth = width_for(SMALLEST_WIDTH);
         presenter.PreferredMinimumHeight = height_for(SMALLEST_HEIGHT);
      }

      int width = width_for(START_WIDTH);
      int height = height_for(START_HEIGHT);

      // Centred in the free area.
      AppWindow.MoveAndResize(new RectInt32(free.X + (free.Width - width >> 1), free.Y + (free.Height - height >> 1),
                                            width, height));
   }

   private void refresh()
   {
      Title = studio.title;
      layout?.refresh();
   }

   private void ask_before_closing(AppWindow sender, AppWindowClosingEventArgs e)
   {
      if (!closing && studio.dirty)
      {
         e.Cancel = true;
         _ = close();
      }
      else
      {
         layout?.leave();
         studio.stop();
      }
   }

   private async Task close()
   {
      if (await studio.settle_changes())
      {
         closing = true;
         Close();
      }
   }
}
