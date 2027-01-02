using Jade.App.Controls;
using Jade.App.Panels;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Button = Microsoft.UI.Xaml.Controls.Button;
using CoreButton = Jade.Core.Panels.Button;

namespace Jade.App.Native;

/// <summary>The row below the title bar: the menus, Save, Undo and Redo, and the buttons that build and start the
/// game.</summary>
internal sealed class CommandRow
{
   /// <summary>The Studio's build buttons: where each is among them.</summary>
   private const int BUILD = 0;
   private const int RUN = 2;
   private const int STOP = 4;

   private const double DISABLED_OPACITY = .5;

   private readonly Studio studio;
   private readonly StudioMenuBar menus;
   private readonly List<Button> quick = [];
   private readonly SplitButton build;
   private readonly SplitButton run;
   private readonly Button stop;

   /// <summary>Creates it.</summary>
   /// <param name="studio">The Studio.</param>
   /// <param name="read_menus">Gives the menus as they are now.</param>
   public CommandRow(Studio studio, Func<IReadOnlyList<Menu>> read_menus)
   {
      this.studio = studio;
      menus = new StudioMenuBar(read_menus);
      StackPanel left = new() { Orientation = Orientation.Horizontal, Children = { menus.bar } };

      for (int i = 0; i < studio.quick_commands.Count; i++)
      {
         int index = i;
         Button made = Icons.button(Icons.of(studio.quick_commands[i].role)!, "", () => run_quick(index));
         quick.Add(made);
         left.Children.Add(made);
      }

      build = split(Icons.BUILD, BUILD);
      run = split(Icons.RUN, RUN);
      stop = Icons.button(Icons.STOP, "Stop the build or the game (Shift+F5)", () => press(STOP));
      StackPanel right = Build.row(stop, build, run);
      Grid.SetColumn(right, 1);
      bar.ColumnDefinitions.Add(new ColumnDefinition { Width = Build.share() });
      bar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
      bar.Children.Add(Build.sideways(left));
      bar.Children.Add(right);
      bar.Padding = new Thickness(Build.SPACING, 0, Build.MARGIN, Build.SPACING);
   }

   /// <summary>The control.</summary>
   public Grid bar { get; } = new();

   /// <summary>Shows what can be done now.</summary>
   public void refresh()
   {
      menus.refresh();
      IReadOnlyList<(ActionRole role, MenuEntry entry)> commands = studio.quick_commands;

      for (int i = 0; i < quick.Count; i++)
      {
         MenuEntry entry = commands[i].entry;
         quick[i].IsEnabled = entry.enabled;
         Icons.describe(quick[i], $"{entry.label} ({entry.shortcut})");
      }

      IReadOnlyList<Node> buttons = studio.build_buttons;
      show(build, (CoreButton)buttons[BUILD]);
      show(run, (CoreButton)buttons[RUN]);
      stop.Visibility = buttons[STOP].enabled ? Visibility.Visible : Visibility.Collapsed;
   }

   private static void show(SplitButton button, CoreButton shown)
   {
      ((TextBlock)((StackPanel)button.Content).Children[1]).Text = shown.label;
      ToolTipService.SetToolTip(button, shown.tip);

      // Its arrow stays usable: what to build can be chosen while a build runs.
      button.Opacity = shown.enabled ? 1 : DISABLED_OPACITY;
   }

   private SplitButton split(string glyph, int index)
   {
      MenuFlyout menu = new();
      menu.Opening += (_, _) =>
      {
         menu.Items.Clear();
         Looks.fill(menu.Items, ((MenuButton)studio.build_buttons[index + 1]).entries);
      };
      SplitButton made = new() { Content = Icons.labelled(glyph, ""), Flyout = menu };
      made.Click += (_, _) => press(index);
      return made;
   }

   private void press(int index)
   {
      if (studio.build_buttons[index] is CoreButton { enabled: true } button)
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
}
