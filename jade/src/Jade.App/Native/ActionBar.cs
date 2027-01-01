using Jade.App.Controls;
using Jade.Core.Panels;
using Button = Jade.Core.Panels.Button;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;
using Windows.UI.Core;

namespace Jade.App.Native;

/// <summary>A list's actions: icons above the list, entries of its menu, and keys.</summary>
internal sealed partial class ActionBar : UserControl
{
   /// <summary>The room it takes above a list.</summary>
   public const double HEIGHT = 40;

   private readonly StackPanel row = new() { Orientation = Orientation.Horizontal };
   private readonly List<(Control control, List<int> actions)> buttons = [];
   private IReadOnlyList<ListAction> actions = [];
   private string? built_for;

   /// <summary>Creates it for a list, whose keys it takes.</summary>
   public ActionBar(UIElement list)
   {
      Content = Build.sideways(row);
      Visibility = Visibility.Collapsed;
      list.PreviewKeyDown += take_key;
   }

   /// <summary>Shows a list's actions.</summary>
   /// <param name="newer">The actions.</param>
   /// <param name="is_enabled">Whether the list takes input.</param>
   public void show(IReadOnlyList<ListAction> newer, bool is_enabled)
   {
      actions = newer;
      string wanted = string.Join('|', actions.Select(action => $"{action.role}:{action.button.label}"));

      if (wanted != built_for)
      {
         built_for = wanted;
         build();
      }

      Visibility = actions.Count > 0 ? Visibility.Visible : Visibility.Collapsed;

      foreach ((Control control, List<int> own) in buttons)
      {
         control.IsEnabled = is_enabled && own.Any(i => actions[i].button.enabled);
         Button first = actions[own[0]].button;
         string name = own.Count > 1 ? "Add" : first.label;
         string keys = own.Count > 1 ? "" : keys_of(actions[own[0]].role);
         Icons.describe(control, $"{name}{keys}{(first.tip is null || own.Count > 1 ? "" : $"\n{first.tip}")}");
         AutomationProperties.SetName(control, name);
      }
   }

   /// <summary>The actions as the entries of a menu.</summary>
   public IReadOnlyList<MenuEntry> entries()
   {
      return actions.Select((action, i) => entry_of(i)).ToList();
   }

   private MenuEntry entry_of(int index)
   {
      Button button = actions[index].button;
      return new MenuEntry(button.label, () => run(index)) { enabled = button.enabled, tip = button.tip };
   }

   /// <summary>Runs an action as it is now: the button on screen may be older.</summary>
   private void run(int index)
   {
      if (actions.ElementAtOrDefault(index) is { button: { enabled: true } button })
      {
         button.click();
      }
   }

   private void build()
   {
      row.Children.Clear();
      buttons.Clear();

      foreach (IGrouping<ActionRole, int> group in Enumerable.Range(0, actions.Count).GroupBy(i => actions[i].role))
      {
         List<int> own = group.ToList();
         string glyph = Icons.of(group.Key)!;
         Control made;

         if (own.Count == 1)
         {
            made = Icons.button(glyph, "", () => run(own[0]));
         }
         else
         {
            // Several things can be added: the icon opens their names.
            MenuFlyout menu = new();
            menu.Opening += (_, _) =>
            {
               menu.Items.Clear();
               Panels.Looks.fill(menu.Items, own.Select(entry_of));
            };
            made = new DropDownButton { Content = Icons.icon(glyph), Flyout = menu };
            Icons.make_plain(made);
         }

         buttons.Add((made, own));
         row.Children.Add(made);
      }
   }

   private static string keys_of(ActionRole role)
   {
      return role switch
      {
         ActionRole.Remove => " (Delete)",
         ActionRole.Rename => " (F2)",
         ActionRole.Up => " (Alt+Up)",
         ActionRole.Down => " (Alt+Down)",
         _ => "",
      };
   }

   private void take_key(object sender, KeyRoutedEventArgs e)
   {
      // A cell being typed in keeps its keys.
      if (e.OriginalSource is TextBox)
      {
         return;
      }

      bool is_alt = InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Menu)
                                       .HasFlag(CoreVirtualKeyStates.Down);
      ActionRole role = (e.Key, is_alt) switch
      {
         (VirtualKey.Delete, false) => ActionRole.Remove,
         (VirtualKey.F2, false) => ActionRole.Rename,
         (VirtualKey.Up, true) => ActionRole.Up,
         (VirtualKey.Down, true) => ActionRole.Down,
         _ => ActionRole.None,
      };

      if (role == ActionRole.None)
      {
         return;
      }

      for (int i = 0; i < actions.Count; i++)
      {
         if (actions[i].role == role)
         {
            e.Handled = true;
            run(i);
            return;
         }
      }
   }
}
