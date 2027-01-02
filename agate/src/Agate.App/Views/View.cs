using Agate.App.Controls;
using Jade.Core.Pages.Native;

namespace Agate.App.Views;

/// <summary>The view all windows and dialogs are shown in.</summary>
internal static class View
{
   /// <summary>The application's name among the settings.</summary>
   public const string APPLICATION = "agate";

   /// <summary>The view in use. Controls ask when they are made, so a change needs the window to be built again.
   /// </summary>
   public static StudioView current { get; set; } = StudioView.Native;

   /// <summary>Whether it is the one that looks like Windows' own programs.</summary>
   public static bool is_native => current == StudioView.Native;
}

/// <summary>What fills the window in one of the views.</summary>
internal abstract class StudioLayout(Element parent) : Window(parent)
{
   /// <summary>Raised when the menus may look different now.</summary>
   public event Action? menus_changed;

   /// <summary>The window's menus as they are now.</summary>
   public abstract IReadOnlyList<Jade.Core.Panels.Menu> menus { get; }

   /// <summary>The Studio changed.</summary>
   public abstract void refresh();

   /// <summary>Shows a line in the status bar.</summary>
   public abstract void show_status(string message);

   /// <summary>Another view takes its place: it lets go of the Studio, which lives longer.</summary>
   public abstract void leave();

   /// <summary>Has the window read the menus again.</summary>
   protected void tell_menus() => menus_changed?.Invoke();
}
