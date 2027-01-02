using Jade.Core.Pages;

namespace Jade.App.Native;

/// <summary>Remembers for the user which panes are closed and how large they are.</summary>
/// <param name="settings">Where.</param>
internal sealed class PaneMemory(UserSettings settings)
{
   private const string PREFIX = Views.View.APPLICATION + "/panes/";

   /// <summary>Whether a pane is shown.</summary>
   public bool is_open(string pane) => settings.get($"{PREFIX}{pane}/open") is not false;

   /// <summary>Opens or closes a pane.</summary>
   public void open(string pane, bool is_open) => settings.set($"{PREFIX}{pane}/open", is_open);

   /// <summary>The size the user gave a pane, or null.</summary>
   public double? size(string pane) => settings.get($"{PREFIX}{pane}/size") is long size ? size : null;

   /// <summary>Remembers a pane's size, where it is another one.</summary>
   public void resize(string pane, double size)
   {
      long rounded = (long)Math.Round(size);

      if (this.size(pane) != rounded)
      {
         settings.set($"{PREFIX}{pane}/size", rounded);
      }
   }
}
