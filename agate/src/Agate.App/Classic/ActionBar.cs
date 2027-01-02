using Agate.App.Controls;
using Agate.App.Native;
using Jade.Core.Panels;
using Button = Jade.Core.Panels.Button;
using Menu = Agate.App.Controls.Menu;

namespace Agate.App.Classic;

/// <summary>A list's actions: buttons above it, entries of its menu, and keys.</summary>
internal sealed class ActionBar(Element parent)
{
   private static readonly Dictionary<int, (ActionRole role, string name)> keys = new()
   {
      [InputCode.KEY_DELETE] = (ActionRole.Remove, "Delete"),
      [InputCode.KEY_F2] = (ActionRole.Rename, "F2"),
      [InputCode.KEY_UP | InputCode.WITH_ALT] = (ActionRole.Up, "Alt+Up"),
      [InputCode.KEY_DOWN | InputCode.WITH_ALT] = (ActionRole.Down, "Alt+Down"),
   };

   private IReadOnlyList<ListAction> actions = [];

   /// <summary>The control.</summary>
   public ToolBar bar { get; } = new(parent);

   /// <summary>Shows a list's actions.</summary>
   /// <param name="newer">The actions.</param>
   /// <param name="is_enabled">Whether the list takes input.</param>
   public void show(IReadOnlyList<ListAction> newer, bool is_enabled)
   {
      actions = newer;
      bar.show(Enumerable.Range(0, actions.Count).GroupBy(i => actions[i].role)
                         .Select(ToolItem? (own) => item_of(own.ToList(), is_enabled)).ToList());
      bar.show(actions.Count > 0);
   }

   /// <summary>The entries of the list's menu: the panel's own, then the actions it doesn't have itself.</summary>
   public static IReadOnlyList<MenuEntry> merge(IReadOnlyList<MenuEntry> own, ActionBar? bar)
   {
      List<MenuEntry> more = bar is null ? []
         : Enumerable.Range(0, bar.actions.Count).Select(bar.entry_of)
                     .Where(entry => own.All(other => other.label != entry.label)).ToList();
      return [.. own, .. own.Count > 0 && more.Count > 0 ? new[] { new MenuEntry() } : [], .. more];
   }

   /// <summary>Runs the action a key stands for.</summary>
   /// <returns>Whether there is one.</returns>
   public bool press_key(int key)
   {
      if (!keys.TryGetValue(key, out (ActionRole role, string name) wanted))
      {
         return false;
      }

      int index = actions.ToList().FindIndex(action => action.role == wanted.role);

      if (index < 0)
      {
         return false;
      }

      run(index);
      return true;
   }

   private ToolItem item_of(IReadOnlyList<int> own, bool is_enabled)
   {
      ActionRole role = actions[own[0]].role;
      bool can_run = is_enabled && own.Any(i => actions[i].button.enabled);

      if (own.Count > 1)
      {
         // Several things can be added: the button opens their names.
         return new ToolItem(Icons.of(role), role.ToString(), null)
         {
            is_enabled = can_run, open = place => Menu.of(own.Select(entry_of)).pop_up(place),
         };
      }

      Button button = actions[own[0]].button;
      string tip = $"{button.label}{key_of(role)}{(button.tip is null ? "" : $"\r\n{button.tip}")}";
      return new ToolItem(Icons.of(role), tip, () => run(own[0])) { is_enabled = can_run };
   }

   private MenuEntry entry_of(int index)
   {
      ListAction action = actions[index];
      bool is_only = actions.Count(other => other.role == action.role) == 1;
      string? key = is_only ? keys.Values.FirstOrDefault(key => key.role == action.role).name : null;
      return new MenuEntry(action.button.label, () => run(index))
      {
         enabled = action.button.enabled, tip = action.button.tip, shortcut = key,
      };
   }

   private static string key_of(ActionRole role)
   {
      return keys.Values.FirstOrDefault(key => key.role == role).name is string name ? $" ({name})" : "";
   }

   /// <summary>Runs an action as it is now: the button on the screen may be older.</summary>
   private void run(int index)
   {
      if (actions.ElementAtOrDefault(index) is { button: { enabled: true } button })
      {
         button.click();
      }
   }
}
