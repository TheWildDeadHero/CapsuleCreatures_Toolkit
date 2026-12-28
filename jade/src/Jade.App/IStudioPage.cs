using Jade.Core.Worlds;
using Microsoft.UI.Xaml;

namespace Jade.App;

/// <summary>A page of the Studio window. The window's menus act on the page shown.</summary>
internal interface IStudioPage
{
   /// <summary>Raised when the unsaved state or the undo steps may have changed.</summary>
   event Action? changed;

   /// <summary>Raised with a line for the status bar.</summary>
   event Action<string>? status;

   /// <summary>The page's name.</summary>
   string title { get; }

   /// <summary>What the window shows.</summary>
   UIElement view { get; }

   /// <summary>Whether there are unsaved changes.</summary>
   bool dirty { get; }

   /// <summary>What Undo would take back, or null.</summary>
   string? undo_label { get; }

   /// <summary>What Redo would apply again, or null.</summary>
   string? redo_label { get; }

   /// <summary>Shows another world.</summary>
   void open(World world);

   /// <summary>Saves every change.</summary>
   void save();

   /// <summary>Takes the last change back.</summary>
   void undo();

   /// <summary>Applies the last change taken back again.</summary>
   void redo();
}
