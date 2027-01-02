using System.Diagnostics;
using System.Text;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>Other programs: run to their end, stopped, and started in another way.</summary>
[Collection(SharedSettings.NAME)]
public sealed class ProgramTests : IDisposable
{
   /// <summary>Seconds a program gets that never ends; a shell takes a while to start on a busy Windows.</summary>
   private const int SHORT_LIMIT = 15;

   private readonly Func<ProgramStart, IRunningProgram> usual = Programs.starter;

   public void Dispose() => Programs.starter = usual;

   /// <summary>A shell command, or null where there is no such shell.</summary>
   private static string[]? shell(string script) => Programs.find("sh") is string sh ? [sh, "-c", script] : null;

   [Fact]
   public void a_program_reads_and_prints_more_than_a_pipe_holds()
   {
      if (shell("cat; echo wrong >&2; exit 3") is not { } command)
      {
         return;
      }

      string text = string.Concat(Enumerable.Repeat("a line of the input\n", 50_000));
      ProgramRun run = Programs.run(command, TimeSpan.FromSeconds(30), Encoding.UTF8.GetBytes(text));
      Assert.Equal((3, "wrong\n"), (run.exit_code, run.errors));
      Assert.Equal(text, run.output);
   }

   [Fact]
   public void a_program_that_takes_too_long_is_ended()
   {
      if (shell("echo first; sleep 60") is not { } command)
      {
         return;
      }

      List<string> seen = [];
      Assert.Throws<ProgramTimeoutError>(() => Programs.run(
         command, TimeSpan.FromSeconds(SHORT_LIMIT), null, lines => seen.AddRange(lines.Select(line => line.text))));
      Assert.Equal(["first"], seen);
      Assert.Throws<DocumentError>(() => Programs.run(["no-such-program-here"], null));
   }

   [Fact]
   public void a_slow_python_script_is_read_to_its_end()
   {
      string script = Path.Combine(Directory.CreateTempSubdirectory("jade-script-").FullName, "slow.py");
      File.WriteAllText(script, """
         import sys, time
         time.sleep(3)
         print(len(sys.stdin.buffer.read()), "read")
         """);
      Stopwatch time = Stopwatch.StartNew();
      ProgramRun run = Programs.run(PythonEditor.script(script), TimeSpan.FromSeconds(30), new byte[100_000]);
      Directory.Delete(Path.GetDirectoryName(script)!, true);
      Assert.True(run.output == "100000 read\n", $"{run} after {time.Elapsed}");
   }

   [Fact]
   public void another_starter_takes_the_place_of_the_systems()
   {
      Programs.starter = start => new Echo(start);
      ProgramRun run = Programs.run(["say", "this"], null);
      Assert.Equal((0, "say this\n"), (run.exit_code, run.output));
   }

   /// <summary>A program that only prints its command.</summary>
   private sealed class Echo(ProgramStart start) : IRunningProgram
   {
      public int? exit_code => 0;

      public List<PrintedLine> new_lines() => [new PrintedLine(string.Join(' ', start.command), false)];

      public void wait(TimeSpan longest)
      {
      }

      public void stop()
      {
      }

      public void Dispose()
      {
      }
   }
}
