using Jade.Core.Panels;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;
using MenuEntry = Jade.Core.Panels.MenuEntry;

namespace Jade.App.Panels;

/// <summary>The window's menu bar.</summary>
/// <param name="read">Gives the menus as they are now.</param>
internal sealed class StudioMenuBar(Func<IReadOnlyList<Menu>> read)
{
   /// <summary>The comma key, which the list of keys has no name for.</summary>
   private const VirtualKey COMMA = (VirtualKey)188;

   private string? shown;

   /// <summary>The control.</summary>
   public MenuBar bar { get; } = new();

   /// <summary>Shows the menus again when a text, a tick or what can be chosen changed.</summary>
   public void refresh()
   {
      IReadOnlyList<Menu> menus = read();
      string wanted = string.Join('\n', menus.Select(menu => $"{menu.title}{describe(menu.entries)}"));

      if (wanted == shown)
      {
         return;
      }

      shown = wanted;
      bar.Items.Clear();

      for (int i = 0; i < menus.Count; i++)
      {
         MenuBarItem item = new() { Title = menus[i].title };
         fill(item.Items, menus[i].entries, [i]);
         bar.Items.Add(item);
      }
   }

   private static string describe(IReadOnlyList<MenuEntry> entries)
   {
      return $"({string.Join('|', entries.Select(e => $"{e.label},{e.enabled},{e.ticked},{e.shortcut}" +
                                                      describe(e.entries)))})";
   }

   private void fill(IList<MenuFlyoutItemBase> items, IReadOnlyList<MenuEntry> entries, int[] place)
   {
      for (int i = 0; i < entries.Count; i++)
      {
         items.Add(make(entries[i], [.. place, i]));
      }
   }

   private MenuFlyoutItemBase make(MenuEntry entry, int[] place)
   {
      if (entry.entries.Count > 0)
      {
         MenuFlyoutSubItem inner = new() { Text = entry.label, IsEnabled = entry.enabled };
         fill(inner.Items, entry.entries, place);
         return inner;
      }

      if (entry.label.Length == 0)
      {
         return new MenuFlyoutSeparator();
      }

      MenuFlyoutItem item = entry.ticked is bool ticked ? new ToggleMenuFlyoutItem { IsChecked = ticked } : new();
      item.Text = entry.label;
      item.IsEnabled = entry.enabled;
      ToolTipService.SetToolTip(item, entry.tip);
      item.Click += (_, _) => choose(place);

      if (entry.shortcut is not null)
      {
         item.KeyboardAccelerators.Add(accelerator(entry.shortcut));
      }

      return item;
   }

   /// <summary>Runs the entry at a place now: the item may be older than what the menus do by now.</summary>
   private void choose(int[] place)
   {
      IReadOnlyList<MenuEntry> entries = read()[place[0]].entries;

      foreach (int index in place[1..^1])
      {
         entries = entries[index].entries;
      }

      if (entries.ElementAtOrDefault(place[^1]) is { enabled: true } entry)
      {
         entry.click?.Invoke();
      }
   }

   private static KeyboardAccelerator accelerator(string shortcut)
   {
      string[] parts = shortcut.Split('+');
      string key = parts[^1];
      return new KeyboardAccelerator
      {
         Key = key == "," ? COMMA
            : key.Length == 1 && char.IsAsciiDigit(key[0])
               ? VirtualKey.Number0 + (key[0] - '0')
               : Enum.Parse<VirtualKey>(key),
         Modifiers = parts[..^1].Aggregate(VirtualKeyModifiers.None, (found, part) => found | part switch
         {
            "Ctrl" => VirtualKeyModifiers.Control,
            "Shift" => VirtualKeyModifiers.Shift,
            "Alt" => VirtualKeyModifiers.Menu,
            _ => throw new ArgumentException(shortcut),
         }),
      };
   }
}
