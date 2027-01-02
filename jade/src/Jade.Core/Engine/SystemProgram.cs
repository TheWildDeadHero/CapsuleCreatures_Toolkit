using System.Collections.Concurrent;
using System.ComponentModel;
using System.Diagnostics;
using System.Text;
using Jade.Core.Documents;

namespace Jade.Core.Engine;

/// <summary>
/// A program started as a process of the system. Threads of its own read what it prints and write what it reads: a
/// blocked reader must not take a thread of the shared pool.
/// </summary>
internal sealed class SystemProgram : IRunningProgram
{
   private const int STREAMS = 2;

   private static readonly TimeSpan patience = TimeSpan.FromSeconds(1);
   private static readonly TimeSpan nap = TimeSpan.FromMilliseconds(1);

   private readonly Process process;
   private readonly ConcurrentQueue<PrintedLine> printed = new();
   private Stopwatch? since_end;
   private int closed_streams;

   /// <summary>Starts a program.</summary>
   /// <exception cref="DocumentError">It does not start.</exception>
   public SystemProgram(ProgramStart wanted)
   {
      string program = Programs.find(wanted.command[0], wanted.environment.GetValueOrDefault("PATH")) ??
                       wanted.command[0];
      ProcessStartInfo start = new(program, wanted.command.Skip(1))
      {
         RedirectStandardInput = wanted.input is not null,
         RedirectStandardOutput = true, RedirectStandardError = true, UseShellExecute = false, CreateNoWindow = true,
         StandardOutputEncoding = Encoding.UTF8, StandardErrorEncoding = Encoding.UTF8,
         WorkingDirectory = wanted.folder ?? "",
      };

      foreach ((string name, string value) in wanted.environment)
      {
         start.Environment[name] = value;
      }

      ShippedPython.put_first(start.Environment, ShippedPython.program);

      try
      {
         process = Process.Start(start)!;
      }
      catch (Win32Exception e)
      {
         throw new DocumentError($"cannot start {Path.GetFileName(wanted.command[0])}: {e.Message}");
      }

      StreamReader output = process.StandardOutput;
      StreamReader errors = process.StandardError;
      run_beside(() => read(output, false));
      run_beside(() => read(errors, true));

      if (wanted.input is byte[] input)
      {
         StreamWriter to = process.StandardInput;
         run_beside(() => write(to, input));
      }
   }

   /// <inheritdoc/>
   public int? exit_code
   {
      get
      {
         if (!process.HasExited)
         {
            return null;
         }

         // The last lines may still be on their way; a program it left behind may keep the output open for good.
         // The time is taken here: Windows tells the exit code of an ending process before it knows when it ended.
         since_end ??= Stopwatch.StartNew();
         return is_read || since_end.Elapsed > patience ? process.ExitCode : null;
      }
   }

   private bool is_read => Volatile.Read(ref closed_streams) == STREAMS;

   /// <inheritdoc/>
   public List<PrintedLine> new_lines()
   {
      List<PrintedLine> lines = [];

      while (printed.TryDequeue(out PrintedLine line))
      {
         lines.Add(line);
      }

      return lines;
   }

   /// <inheritdoc/>
   public void wait(TimeSpan longest)
   {
      if (process.WaitForExit(longest) && !is_read)
      {
         Thread.Sleep(nap);
      }
   }

   /// <inheritdoc/>
   public void stop()
   {
      try
      {
         process.Kill(true);
         process.WaitForExit(patience);
      }
      catch (InvalidOperationException)
      {
         // It ended by itself meanwhile.
      }
   }

   /// <inheritdoc/>
   public void Dispose() => process.Dispose();

   private static void run_beside(Action work) => new Thread(() => work()) { IsBackground = true }.Start();

   private void read(StreamReader from, bool is_error)
   {
      try
      {
         while (from.ReadLine() is string line)
         {
            printed.Enqueue(new PrintedLine(line, is_error));
         }
      }
      catch (Exception e) when (e is IOException or ObjectDisposedException)
      {
         // Nobody listens any more.
      }

      Interlocked.Increment(ref closed_streams);
   }

   private static void write(StreamWriter to, byte[] input)
   {
      try
      {
         to.BaseStream.Write(input);
         to.Close();
      }
      catch (Exception e) when (e is IOException or ObjectDisposedException)
      {
         // It ended without reading everything; its exit code and messages say why.
      }
   }
}
