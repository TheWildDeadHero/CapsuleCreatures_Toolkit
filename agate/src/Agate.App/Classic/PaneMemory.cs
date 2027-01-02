using Jade.Core.Pages;

namespace Agate.App.Classic;

/// <summary>Remembers for the user which panes are closed and how large they are.</summary>
/// <param name="settings">Where.</param>
internal sealed class PaneMemory(UserSettings settings)
{
   private const string PREFIX = Views.View.APPLICATION + "/panes/";

   /// <summary>Whether a pane, or a bar of the window, is shown.</summary>
   public bool is_open(string pane) => settings.get($"{PREFIX}{pane}/open") is not false;

   /// <summary>Opens a pane that is closed, or closes it.</summary>
   public void toggle(string pane) => settings.set($"{PREFIX}{pane}/open", !is_open(pane));

   /// <summary>A size the user gave a pane, or null.</summary>
   /// <param name="pane">The pane.</param>
   /// <param name="is_height">Whether its height in a column it shares is meant.</param>
   public int? size(string pane, bool is_height = false)
   {
      return settings.get(key_of(pane, is_height)) is long size ? (int)size : null;
   }

   /// <summary>Remembers a size the user gave a pane.</summary>
   public void resize(string pane, bool is_height, int size) => settings.set(key_of(pane, is_height), (long)size);

   private static string key_of(string pane, bool is_height) => $"{PREFIX}{pane}/{(is_height ? "height" : "size")}";
}
