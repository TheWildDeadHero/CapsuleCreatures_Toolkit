using Jade.App.Controls;
using Jade.App.Panels;
using Jade.Core.Pages;
using Jade.Core.Pages.Builds;
using Jade.Core.Panels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Button = Microsoft.UI.Xaml.Controls.Button;
using CoreButton = Jade.Core.Panels.Button;

namespace Jade.App.Native;

/// <summary>The row below the title bar: the menus, Save, Undo and Redo, and the lists and buttons that build the game.
/// </summary>
internal sealed class CommandRow
{
   private readonly Studio studio;
   private readonly StudioMenuBar menus;
   private readonly List<Button> quick = [];
   private readonly ComboBox type;
   private readonly ComboBox target;
   private readonly Button start;
   private readonly Button stop;
   private bool is_showing;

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

      type = list("Build type", controls => controls.type);
      target = list("Build target", controls => controls.target);
      start = Icons.button(Icons.RUN, "", () => press(studio.build_controls.start));
      stop = Icons.button(Icons.STOP, "", () => press(studio.build_controls.stop));
      StackPanel right = Build.row(type, target, start, stop);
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

      BuildControls controls = studio.build_controls;
      is_showing = true;
      show(type, controls.type);
      show(target, controls.target);
      is_showing = false;
      show(start, controls.start);
      show(stop, controls.stop);
   }

   private static void show(Button button, CoreButton shown)
   {
      button.IsEnabled = shown.enabled;
      Icons.describe(button, $"{shown.label}: {shown.tip}");
   }

   private static void show(ComboBox box, Choice shown)
   {
      if (box.ItemsSource is not IReadOnlyList<string> options || !options.SequenceEqual(shown.options))
      {
         box.ItemsSource = shown.options.ToList();
      }

      box.SelectedIndex = shown.selected;
      box.IsEnabled = shown.enabled;
      ToolTipService.SetToolTip(box, shown.tip);
   }

   /// <summary>A drop-down list of the build.</summary>
   /// <param name="name">What it chooses, for screen readers.</param>
   /// <param name="read">Finds it among the controls as they are now.</param>
   private ComboBox list(string name, Func<BuildControls, Choice> read)
   {
      ComboBox made = new() { VerticalAlignment = VerticalAlignment.Center };
      AutomationProperties.SetName(made, name);
      made.SelectionChanged += (_, _) =>
      {
         // Only what the user chooses counts, not what refresh() shows.
         if (!is_showing && made.SelectedIndex >= 0)
         {
            read(studio.build_controls).select(made.SelectedIndex);
         }
      };
      return made;
   }

   private static void press(CoreButton button)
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
}
