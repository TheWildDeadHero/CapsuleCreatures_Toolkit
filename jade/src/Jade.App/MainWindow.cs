using System.Text.Json;
using Jade.App.Controls;
using Jade.App.Maps;
using Jade.Core.Documents;
using Jade.Core.Worlds;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.Windows.Storage.Pickers;
using Windows.Graphics;
using Windows.System;

namespace Jade.App;

/// <summary>The Studio window: its menus, the page shown and the status bar.</summary>
internal sealed partial class MainWindow : Window
{
   private const string APP_NAME = "CapsuleCreatures Studio";

   /// <summary>Size the window opens at, where the screen has room for it.</summary>
   private const double START_WIDTH = 1440;
   private const double START_HEIGHT = 900;

   /// <summary>Smallest size at which the tools, both panes and a useful part of the map fit.</summary>
   private const double SMALLEST_WIDTH = 960;
   private const double SMALLEST_HEIGHT = 640;

   private readonly IStudioPage page = new MapPage();
   private readonly MenuFlyoutItem save_item;
   private readonly MenuFlyoutItem undo_item;
   private readonly MenuFlyoutItem redo_item;
   private readonly TextBlock status = new() { TextTrimming = TextTrimming.CharacterEllipsis };
   private readonly Dialogs dialogs;
   private string? file;

   /// <summary>Set once the user agreed to close, so the question is not asked again.</summary>
   private bool closing;

   /// <summary>Creates the window.</summary>
   public MainWindow()
   {
      save_item = menu_item("Save all", VirtualKey.S, () => save());
      undo_item = menu_item("Undo", VirtualKey.Z, page.undo);
      redo_item = menu_item("Redo", VirtualKey.Y, page.redo);
      MenuBarItem file_menu = new() { Title = "File" };
      file_menu.Items.Add(menu_item("Open...", VirtualKey.O, () => _ = choose_file()));
      file_menu.Items.Add(save_item);
      file_menu.Items.Add(new MenuFlyoutSeparator());
      file_menu.Items.Add(menu_item("Exit", null, () => _ = close()));
      MenuBarItem edit_menu = new() { Title = "Edit", Items = { undo_item, redo_item } };

      status.Margin = new Thickness(Build.MARGIN, 0, Build.MARGIN, Build.SPACING);
      Grid root = Build.rows((new MenuBar { Items = { file_menu, edit_menu } }, GridLength.Auto),
                             (page.view, Build.share()), (status, GridLength.Auto));
      Content = root;
      SystemBackdrop = new MicaBackdrop();
      dialogs = new Dialogs(root);

      page.changed += refresh;
      page.status += message => status.Text = message;
      AppWindow.Closing += ask_before_closing;

      // The screen's scale is known once the content is loaded.
      root.Loaded += (_, _) => fit_to_screen(root.XamlRoot.RasterizationScale);
      refresh();
   }

   /// <summary>Opens a game (reference/project.json) or a world (world.json).</summary>
   public void open(string path)
   {
      try
      {
         World world = World.open(GameFile.world_path(path));
         file = path;
         status.Text = "";
         page.open(world);
      }
      catch (Exception e) when (is_file_problem(e))
      {
         // The window may not be up yet, and a dialog needs it: the status bar always works.
         status.Text = $"Cannot open {path}: {e.Message}";
      }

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

   private static bool is_file_problem(Exception e)
   {
      return e is DocumentError or JsonException or IOException or UnauthorizedAccessException;
   }

   private static MenuFlyoutItem menu_item(string label, VirtualKey? key, Action click)
   {
      MenuFlyoutItem item = new() { Text = label };
      item.Click += (_, _) => click();

      if (key is VirtualKey shortcut)
      {
         item.KeyboardAccelerators.Add(
            new KeyboardAccelerator { Key = shortcut, Modifiers = VirtualKeyModifiers.Control });
      }

      return item;
   }

   private void refresh()
   {
      string name = file is null ? "" : $"{Path.GetFileName(file)}{(page.dirty ? " *" : "")} - ";
      Title = name + APP_NAME;
      save_item.IsEnabled = page.dirty;
      undo_item.IsEnabled = page.undo_label is not null;
      redo_item.IsEnabled = page.redo_label is not null;
      undo_item.Text = page.undo_label is string undo ? $"Undo {undo}" : "Undo";
      redo_item.Text = page.redo_label is string redo ? $"Redo {redo}" : "Redo";
   }

   /// <summary>Saves every change.</summary>
   /// <returns>Whether everything was written.</returns>
   private bool save()
   {
      try
      {
         page.save();
         status.Text = "Saved";
         return true;
      }
      catch (Exception e) when (is_file_problem(e))
      {
         status.Text = $"Not saved: {e.Message}";
         refresh();
         return false;
      }
   }

   /// <summary>Asks about unsaved changes.</summary>
   /// <returns>Whether to go on.</returns>
   private async Task<bool> settle_changes()
   {
      if (!page.dirty)
      {
         return true;
      }

      return await dialogs.ask_to_save() switch
      {
         ContentDialogResult.Primary => save(),
         ContentDialogResult.Secondary => true,
         _ => false,
      };
   }

   private async Task choose_file()
   {
      if (!await settle_changes())
      {
         return;
      }

      FileOpenPicker picker = new(AppWindow.Id) { FileTypeFilter = { ".json" } };

      if (await picker.PickSingleFileAsync() is { } picked)
      {
         open(picked.Path);
      }
   }

   private void ask_before_closing(AppWindow sender, AppWindowClosingEventArgs e)
   {
      if (!closing && page.dirty)
      {
         e.Cancel = true;
         _ = close();
      }
   }

   private async Task close()
   {
      if (await settle_changes())
      {
         closing = true;
         Close();
      }
   }
}
