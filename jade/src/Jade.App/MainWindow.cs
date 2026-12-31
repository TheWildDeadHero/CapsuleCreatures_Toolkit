using Jade.App.Controls;
using Jade.App.Panels;
using Jade.Core.Panels;
using Jade.Core.Pages;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Graphics;

namespace Jade.App;

/// <summary>The Studio window: the menu bar, the Studio and the status bar.</summary>
internal sealed partial class MainWindow : Window
{
   /// <summary>Size the window opens at, where the screen has room for it.</summary>
   private const double START_WIDTH = 1500;
   private const double START_HEIGHT = 900;

   /// <summary>Smallest size at which the tools, both panes and a useful part of the map fit.</summary>
   private const double SMALLEST_WIDTH = 960;
   private const double SMALLEST_HEIGHT = 640;

   private readonly Studio studio = new(UserSettings.of_user);
   private readonly StudioMenuBar menus;
   private readonly TextBlock status = new() { TextTrimming = TextTrimming.CharacterEllipsis };

   /// <summary>Set once the user agreed to close, so the question is not asked again.</summary>
   private bool closing;

   /// <summary>Creates the window.</summary>
   public MainWindow()
   {
      menus = new StudioMenuBar(() => studio.menus);
      status.Margin = new Thickness(Build.MARGIN, 0, Build.MARGIN, Build.SPACING);
      ContentControl place = new()
      {
         HorizontalContentAlignment = HorizontalAlignment.Stretch,
         VerticalContentAlignment = VerticalAlignment.Stretch,
      };
      Grid root = Build.rows((menus.bar, GridLength.Auto), (place, Build.share()), (status, GridLength.Auto));
      Content = root;
      SystemBackdrop = new MicaBackdrop();

      studio.host = new WindowHost(this, root);
      studio.changed += refresh;
      studio.status += message => status.Text = message;
      studio.quit_asked += () => _ = close();
      place.Content = new PanelView(studio);
      AppWindow.Closing += ask_before_closing;

      // The screen's scale is known once the content is loaded.
      root.Loaded += (_, _) => fit_to_screen(root.XamlRoot.RasterizationScale);
      refresh();
   }

   /// <summary>Opens a game (reference/project.json) or a world (world.json).</summary>
   public void open(string path) => _ = studio.open(path);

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
      menus.refresh();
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
