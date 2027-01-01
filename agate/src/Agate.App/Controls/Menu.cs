using Agate.App.Native;
using MenuEntry = Jade.Core.Panels.MenuEntry;

namespace Agate.App.Controls;

/// <summary>A menu of a window's menu bar, or one that comes up on a right click.</summary>
internal sealed class Menu
{
   /// <summary>The first number given to an entry; lower ones are the system's (1 is Enter, 2 is Escape).</summary>
   private const int FIRST_ID = 100;

   private static readonly Dictionary<int, Action> actions = [];
   private static int next_id = FIRST_ID;

   private readonly List<int> own_ids = [];
   private readonly List<Menu> children = [];
   private readonly Dictionary<MenuEntry, int> ids = new(ReferenceEqualityComparer.Instance);

   /// <summary>Creates a menu.</summary>
   /// <param name="is_bar">Whether it is a menu bar.</param>
   public Menu(bool is_bar = false)
   {
      handle = is_bar ? Win32.CreateMenu() : Win32.CreatePopupMenu();
   }

   /// <summary>The system's handle.</summary>
   public nint handle { get; }

   /// <summary>Runs the entry with a number.</summary>
   /// <returns>Whether there is one.</returns>
   public static bool run(int id)
   {
      if (!actions.TryGetValue(id, out Action? action))
      {
         return false;
      }

      action();
      return true;
   }

   /// <summary>Adds an entry. Names from the project's files go through <see cref="plain"/> first.</summary>
   /// <returns>The entry's number.</returns>
   public int add(string label, Action click) => add(label, click, 0);

   private int add(string label, Action click, uint state)
   {
      int id = next_id++;
      actions[id] = click;
      own_ids.Add(id);
      Win32.AppendMenuW(handle, state, id, label);
      return id;
   }

   /// <summary>Adds a menu inside this one.</summary>
   public void add(string label, Menu child)
   {
      children.Add(child);
      Win32.AppendMenuW(handle, MenuCode.POPUP, child.handle, label);
   }

   /// <summary>Adds a line between entries.</summary>
   public void add_separator() => Win32.AppendMenuW(handle, MenuCode.SEPARATOR, 0, null);

   /// <summary>Makes a menu of a panel's entries.</summary>
   public static Menu of(IEnumerable<MenuEntry> entries)
   {
      Menu menu = new();
      menu.fill(entries, entry => entry.click);
      return menu;
   }

   /// <summary>Adds a panel's entries.</summary>
   /// <param name="entries">The entries.</param>
   /// <param name="action_of">Gives what an entry does, or null.</param>
   public void fill(IEnumerable<MenuEntry> entries, Func<MenuEntry, Action?> action_of)
   {
      foreach (MenuEntry entry in entries)
      {
         string label = plain(entry.label) + (entry.shortcut is null ? "" : $"\t{entry.shortcut}");
         uint state = (entry.enabled ? 0 : MenuCode.GRAYED) | (entry.ticked == true ? MenuCode.CHECKED : 0);

         if (entry.entries.Count > 0)
         {
            Menu inner = new();
            inner.fill(entry.entries, action_of);
            children.Add(inner);
            Win32.AppendMenuW(handle, MenuCode.POPUP | state, inner.handle, label);
         }
         else if (action_of(entry) is Action click)
         {
            ids[entry] = add(label, click, state);
         }
         else if (entry.label.Length > 0)
         {
            Win32.AppendMenuW(handle, MenuCode.GRAYED, 0, label);
         }
         else
         {
            add_separator();
         }
      }
   }

   /// <summary>The numbers of the entries of this menu with keys of their own, those inside included.</summary>
   public IEnumerable<(string shortcut, int id)> shortcuts =>
      ids.Where(pair => pair.Key.shortcut is not null).Select(pair => (pair.Key.shortcut!, pair.Value))
         .Concat(children.SelectMany(child => child.shortcuts));

   /// <summary>Shows the menu, runs what the user chose, and removes the menu.</summary>
   /// <param name="place">Its corner on the screen, or null for the mouse's place.</param>
   public void pop_up(Point? place = null)
   {
      Win32.GetCursorPos(out Point at);
      at = place ?? at;
      int id = Win32.TrackPopupMenu(handle, MenuCode.RETURN_COMMAND | MenuCode.RIGHT_BUTTON, at.x, at.y, 0,
                                    Dialogs.top_window, 0);
      Action? action = actions.GetValueOrDefault(id);
      remove();
      action?.Invoke();
   }

   /// <summary>A name as a menu shows it, its "&amp;" signs kept.</summary>
   public static string plain(string name) => name.Replace("&", "&&");

   /// <summary>Removes the menu and those inside it.</summary>
   public void remove()
   {
      forget();

      // Takes the menus inside with it.
      Win32.DestroyMenu(handle);
   }

   private void forget()
   {
      own_ids.ForEach(id => actions.Remove(id));
      children.ForEach(child => child.forget());
   }
}
