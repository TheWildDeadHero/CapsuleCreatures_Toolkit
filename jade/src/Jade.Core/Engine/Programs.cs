using System.Diagnostics;
using Jade.Core.Documents;

namespace Jade.Core.Engine;

/// <summary>What to start.</summary>
/// <param name="command">The program and its arguments.</param>
public sealed record ProgramStart(IReadOnlyList<string> command)
{
   /// <summary>The folder it runs in, or null for this program's.</summary>
   public string? folder { get; init; }

   /// <summary>What is added to its environment.</summary>
   public IReadOnlyDictionary<string, string> environment { get; init; } = new Dictionary<string, string>();

   /// <summary>What it reads from its standard input, or null.</summary>
   public byte[]? input { get; init; }
}

/// <summary>A line a program printed.</summary>
/// <param name="text">The line, without its end.</param>
/// <param name="is_error">Whether it was printed as an error.</param>
public readonly record struct PrintedLine(string text, bool is_error);

/// <summary>
/// A program that runs beside this one. Ask it now and then for what it printed: nothing is called from another thread.
/// </summary>
public interface IRunningProgram : IDisposable
{
   /// <summary>What it returned, or null while it runs or may still print.</summary>
   int? exit_code { get; }

   /// <summary>The lines printed since the last call.</summary>
   List<PrintedLine> new_lines();

   /// <summary>Waits until it has ended, but not longer than some time.</summary>
   void wait(TimeSpan longest);

   /// <summary>Ends the program and those it started.</summary>
   void stop();
}

/// <summary>A program that ran to its end.</summary>
/// <param name="exit_code">What it returned; 0 means it worked.</param>
/// <param name="output">What it printed.</param>
/// <param name="errors">What it printed as errors.</param>
internal sealed record ProgramRun(int exit_code, string output, string errors);

/// <summary>Raised when a program took too long and was ended.</summary>
/// <param name="message">What is told.</param>
internal sealed class ProgramTimeoutError(string message) : DocumentError(message);

/// <summary>
/// Starts other programs: every one goes through here. A system whose processes work in another way sets
/// <see cref="starter"/>.
/// </summary>
public static class Programs
{
   private static readonly TimeSpan look_interval = TimeSpan.FromMilliseconds(20);

   /// <summary>Starts a program; throws <see cref="DocumentError"/> when it does not start.</summary>
   public static Func<ProgramStart, IRunningProgram> starter { get; set; } = start => new SystemProgram(start);

   /// <summary>Starts a program that goes on beside this one.</summary>
   /// <exception cref="DocumentError">It does not start.</exception>
   internal static IRunningProgram start(IReadOnlyList<string> command, string folder,
                                         IReadOnlyDictionary<string, string> environment)
   {
      return starter(new ProgramStart(command) { folder = folder, environment = environment });
   }

   /// <summary>Runs a program and waits for its end.</summary>
   /// <param name="command">The program and its arguments.</param>
   /// <param name="limit">The longest time it may take, or null.</param>
   /// <param name="input">What it reads from its standard input, or null.</param>
   /// <param name="look">Called now and then with the lines printed since; it ends the program by throwing.</param>
   /// <exception cref="ProgramTimeoutError">It takes too long.</exception>
   /// <exception cref="DocumentError">It does not start.</exception>
   internal static ProgramRun run(IReadOnlyList<string> command, TimeSpan? limit, byte[]? input = null,
                                  Action<IReadOnlyList<PrintedLine>>? look = null)
   {
      using IRunningProgram program = starter(new ProgramStart(command) { input = input });
      Stopwatch time = Stopwatch.StartNew();
      List<PrintedLine> printed = [];
      int? exit_code = null;

      try
      {
         while (exit_code is null)
         {
            program.wait(look_interval);

            // Asked before the lines are taken, so none is missed.
            exit_code = program.exit_code;
            List<PrintedLine> more = program.new_lines();
            printed.AddRange(more);
            look?.Invoke(more);

            if (exit_code is null && time.Elapsed > limit)
            {
               throw new ProgramTimeoutError($"{command[0]}: no answer in {limit.Value.TotalSeconds} seconds");
            }
         }
      }
      catch
      {
         program.stop();
         throw;
      }

      return new ProgramRun(exit_code.Value, joined(printed.Where(line => !line.is_error)),
                            joined(printed.Where(line => line.is_error)));
   }

   /// <summary>The full path of a program on the system's search path, or null.</summary>
   /// <param name="name">The program.</param>
   /// <param name="search_path">Another search path, or null for the system's.</param>
   internal static string? find(string name, string? search_path = null)
   {
      string[] endings = OperatingSystem.IsWindows() ? [".exe", ".cmd", ".bat", ""] : [""];
      return (search_path ?? Environment.GetEnvironmentVariable("PATH") ?? "")
         .Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries)
         .SelectMany(folder => endings.Select(ending => Path.Combine(folder, name + ending)))
         .FirstOrDefault(File.Exists);
   }

   private static string joined(IEnumerable<PrintedLine> lines) => string.Concat(lines.Select(line => line.text + "\n"));
}
