using Jade.Core.Pages.Native;
using Microsoft.UI.Xaml;

namespace Jade.App.Views;

/// <summary>The view all windows and dialogs are shown in.</summary>
internal static class View
{
   /// <summary>The application's name among the settings.</summary>
   public const string APPLICATION = "jade";

   /// <summary>The view in use. Controls ask when they are made, so a change needs the window to be built again.
   /// </summary>
   public static StudioView current { get; set; } = StudioView.Native;

   /// <summary>Whether it is the one that looks like Windows' own applications.</summary>
   public static bool is_native => current == StudioView.Native;
}

/// <summary>What fills the window in one of the views.</summary>
internal interface IStudioLayout
{
   /// <summary>Everything in the window.</summary>
   FrameworkElement element { get; }

   /// <summary>The bar the window is moved with, or null for the system's.</summary>
   UIElement? title_bar { get; }

   /// <summary>The Studio changed.</summary>
   void refresh();

   /// <summary>Shows a line in the status bar.</summary>
   void show_status(string message);

   /// <summary>Shows where the view is chosen.</summary>
   void show_settings();

   /// <summary>Another view takes its place: it remembers what it has to and lets go of the Studio.</summary>
   void leave();
}
