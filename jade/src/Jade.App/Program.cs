using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;

namespace Jade.App;

/// <summary>Starts the application.</summary>
internal static class Program
{
   [STAThread]
   private static void Main(string[] arguments)
   {
      WinRT.ComWrappersSupport.InitializeComWrappers();

      Application.Start(_ =>
      {
         // Awaited code continues on the window's thread.
         SynchronizationContext.SetSynchronizationContext(
            new DispatcherQueueSynchronizationContext(DispatcherQueue.GetForCurrentThread()));
         new JadeApp(arguments.FirstOrDefault());
      });
   }
}
