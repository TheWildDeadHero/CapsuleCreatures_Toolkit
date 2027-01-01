using System.Collections.Concurrent;

namespace Agate.App.Controls;

/// <summary>
/// Does work beside the window, one piece after the other, on one thread that lasts as long as the program. ReactOS
/// ends the whole program when a .NET thread that has done some work ends, as the threads of the usual pool do.
/// </summary>
internal static class Worker
{
   private static readonly BlockingCollection<Action> waiting = [];
   private static Thread? thread;

   /// <summary>Does a piece of work. Called from the window's thread.</summary>
   /// <returns>Its result, once it is done.</returns>
   public static Task<T> run<T>(Func<T> work)
   {
      if (thread is null)
      {
         thread = new Thread(work_on) { IsBackground = true };
         thread.Start();
      }

      // What waits for the result must not go on here, or the next piece would wait for it.
      TaskCompletionSource<T> promise = new(TaskCreationOptions.RunContinuationsAsynchronously);
      waiting.Add(() =>
      {
         try
         {
            promise.SetResult(work());
         }
         catch (Exception problem)
         {
            // Whoever waits for the result gets it.
            promise.SetException(problem);
         }
      });
      return promise.Task;
   }

   private static void work_on()
   {
      foreach (Action piece in waiting.GetConsumingEnumerable())
      {
         piece();
      }
   }
}
