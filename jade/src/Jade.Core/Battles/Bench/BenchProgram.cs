using System.Text;
using Jade.Core.Documents;
using Jade.Core.Engine;

namespace Jade.Core.Battles.Bench;

/// <summary>Raised when the user stopped a program.</summary>
internal sealed class CancelledError() : DocumentError("cancelled");

/// <summary>Runs programs one after the other, until it is told to stop. Another thread may tell it.</summary>
internal sealed class BenchProgram
{
   private volatile bool is_cancelled;

   /// <summary>Stops the program that runs, and every later one.</summary>
   public void cancel() => is_cancelled = true;

   /// <summary>Runs a program and waits for its end.</summary>
   /// <param name="command">The program and its arguments.</param>
   /// <param name="input">What it reads, or null.</param>
   /// <param name="limit">The longest time it may take, or null.</param>
   /// <param name="printed">Gets each line that is printed.</param>
   /// <exception cref="CancelledError">It was stopped.</exception>
   /// <exception cref="DocumentError">It does not start or takes too long.</exception>
   public (int status, string output, string errors) run(IReadOnlyList<string> command, string? input,
                                                        TimeSpan? limit = null, Action<string>? printed = null)
   {
      stop_if_cancelled();

      try
      {
         ProgramRun ran = Programs.run(command, limit, Encoding.UTF8.GetBytes(input ?? ""), lines =>
         {
            foreach (PrintedLine line in lines)
            {
               printed?.Invoke(line.text);
            }

            stop_if_cancelled();
         });
         return (ran.exit_code, ran.output, ran.errors);
      }
      catch (ProgramTimeoutError)
      {
         throw new DocumentError($"{Path.GetFileName(command[0])} took longer than {limit!.Value.TotalSeconds} s");
      }
   }

   private void stop_if_cancelled()
   {
      if (is_cancelled)
      {
         throw new CancelledError();
      }
   }
}
