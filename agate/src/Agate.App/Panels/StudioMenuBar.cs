using Agate.App.Controls;
using Agate.App.Native;
using Jade.Core.Panels;
using Menu = Agate.App.Controls.Menu;

namespace Agate.App.Panels;

/// <summary>The window's menu bar, made of the Studio's menus, and their keys.</summary>
/// <param name="window">The window.</param>
/// <param name="read">Gives the menus as they are now.</param>
internal sealed unsafe class StudioMenuBar(Element window, Func<IReadOnlyList<Jade.Core.Panels.Menu>> read)
{
   private Menu? bar;
   private string? shown;
   private string? shown_titles;

   /// <summary>The system's handle of the keys.</summary>
   public nint shortcuts { get; private set; }

   /// <summary>Shows the menus again if they look different now.</summary>
   public void refresh()
   {
      IReadOnlyList<Jade.Core.Panels.Menu> menus = read();
      string wanted = string.Join('\n', menus.Select(menu => $"{menu.title}{describe(menu.entries)}"));

      if (wanted == shown)
      {
         return;
      }

      shown = wanted;
      Menu made = new(true);
      Dictionary<MenuEntry, int[]> places = new(ReferenceEqualityComparer.Instance);

      for (int i = 0; i < menus.Count; i++)
      {
         Menu inner = new();
         note_places(menus[i].entries, [i], places);

         // An entry does what the one at its place does when it is chosen, not when the bar was made.
         inner.fill(menus[i].entries, entry => entry.click is null ? null : () => choose(places[entry]));
         made.add($"&{Menu.plain(menus[i].title)}", inner);
      }

      Win32.SetMenu(window.handle, made.handle);
      Win32.DrawMenuBar(window.handle);
      bar?.remove();
      bar = made;
      string titles = string.Join('\n', menus.Select(menu => menu.title));

      if (titles != shown_titles)
      {
         // ReactOS draws the menus of before while the window is filled.
         shown_titles = titles;
         MessageLoop.later(redraw);
      }

      Win32.DestroyAcceleratorTable(shortcuts);
      shortcuts = make_shortcuts(made.shortcuts.ToList());
   }

   /// <summary>Draws the bar again, with the frame it is part of.</summary>
   private void redraw()
   {
      const int WHOLE_FRAME = 1;
      Win32.SendMessageW(window.handle, WindowMessage.PAINT_FRAME, WHOLE_FRAME, 0);
   }

   private static string describe(IReadOnlyList<MenuEntry> entries)
   {
      return $"({string.Join('|', entries.Select(e => $"{e.label},{e.enabled},{e.ticked},{e.shortcut}" +
                                                      describe(e.entries)))})";
   }

   private static void note_places(IReadOnlyList<MenuEntry> entries, int[] place, Dictionary<MenuEntry, int[]> places)
   {
      for (int i = 0; i < entries.Count; i++)
      {
         places[entries[i]] = [.. place, i];
         note_places(entries[i].entries, places[entries[i]], places);
      }
   }

   private void choose(int[] place)
   {
      // A menu leaves the keyboard where it is: what is being typed there counts.
      TextBox.hand_in_typing();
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

   private static nint make_shortcuts(IReadOnlyList<(string shortcut, int id)> entries)
   {
      Accelerator[] keys = entries.Select(entry =>
      {
         string[] parts = entry.shortcut.Split('+');
         return new Accelerator
         {
            flags = parts[..^1].Aggregate(InputCode.ACCELERATOR_VIRTUAL_KEY, (found, part) => (byte)(found | part switch
            {
               "Ctrl" => InputCode.ACCELERATOR_CONTROL,
               "Shift" => InputCode.ACCELERATOR_SHIFT,
               "Alt" => InputCode.ACCELERATOR_ALT,
               _ => throw new ArgumentException(entry.shortcut),
            })),
            key = (ushort)(KeyNames.find(parts[^1]) ?? throw new ArgumentException(entry.shortcut)),
            command = (ushort)entry.id,
         };
      }).ToArray();

      fixed (Accelerator* first = keys)
      {
         return Win32.CreateAcceleratorTableW(first, keys.Length);
      }
   }
}
