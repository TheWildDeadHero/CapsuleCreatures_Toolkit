using System.Diagnostics;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>
/// Records where the program spends its time while the user works: how long each panel takes to show, and when the
/// window did not answer.
/// </summary>
/// <param name="notes">Gives lines about what is open, for the report.</param>
internal sealed class Recorder(Func<IEnumerable<string>> notes)
{
   private const int STALLS_SHOWN = 60;
   private const double TICK = 10;
   private const double SHORTEST_STALL = 50;

   private readonly Dictionary<string, Shows> shows = [];
   private readonly List<(double at, double length, string after)> stalls = [];
   private IDisposable? ticking;
   private long started;
   private long last_tick;
   private string last_shown = "nothing was shown just before";

   /// <summary>Whether it records now.</summary>
   public bool is_recording => ticking is not null;

   /// <summary>Starts recording.</summary>
   public void start(IPanelHost host)
   {
      shows.Clear();
      stalls.Clear();
      started = last_tick = Stopwatch.GetTimestamp();
      ViewTimes.measured += note;
      ticking = host.repeat(TimeSpan.FromMilliseconds(TICK), tick);
   }

   /// <summary>Stops recording and writes the report.</summary>
   /// <param name="folder">The folder for reports.</param>
   /// <returns>The report's file.</returns>
   public string stop(string folder)
   {
      ViewTimes.measured -= note;
      ticking?.Dispose();
      ticking = null;
      DateTime now = DateTime.Now;
      Directory.CreateDirectory(folder);
      string path = Path.Combine(
         folder, string.Create(CultureInfo.InvariantCulture, $"studio-{now:yyyyMMdd-HHmmss}.txt"));
      File.WriteAllText(path, report(now));
      return path;
   }

   /// <summary>Notes how long the window did not answer: a tick that comes late.</summary>
   private void tick()
   {
      long now = Stopwatch.GetTimestamp();
      double late = Stopwatch.GetElapsedTime(last_tick, now).TotalMilliseconds - TICK;

      if (late > SHORTEST_STALL)
      {
         stalls.Add((Stopwatch.GetElapsedTime(started, last_tick).TotalSeconds, late, last_shown));
      }

      last_tick = now;
   }

   private void note(Panel panel, TimeSpan view, TimeSpan controls)
   {
      if (!shows.TryGetValue(panel.id, out Shows? found))
      {
         shows[panel.id] = found = new Shows();
      }

      found.add(view.TotalMilliseconds, controls.TotalMilliseconds);
      last_shown = $"{panel.id} was shown";
   }

   private string report(DateTime now)
   {
      StringBuilder text = new();
      void line(FormattableString shown) => text.AppendLine(shown.ToString(CultureInfo.InvariantCulture));

      line($"CapsuleCreatures studio performance report, {now:yyyy-MM-dd HH:mm:ss}");
      line($"recorded {Stopwatch.GetElapsedTime(started).TotalSeconds:0.0} s");
      line($"");
      line($"Setup:");
      line($"  {RuntimeInformation.FrameworkDescription}, {RuntimeInformation.ProcessArchitecture}");
      line($"  OS: {RuntimeInformation.OSDescription}; {Environment.ProcessorCount} processors");
      line($"  memory in use: {Environment.WorkingSet >> 20} MiB");

      foreach (string note in notes())
      {
         line($"  {note}");
      }

      line($"");
      line(
         $"Stalls over {SHORTEST_STALL} ms: {stalls.Count}, {stalls.Sum(s => s.length):0} ms in all (longest first):");

      foreach ((double at, double length, string after) in stalls.OrderByDescending(s => s.length).Take(STALLS_SHOWN))
      {
         line($"  at {at,7:0.00} s: {length,6:0} ms  after {after}");
      }

      line($"");
      line($"Time by panel, milliseconds (view: working out what it shows; controls: showing it):");
      line($"  {"panel",-20} {"times",7} {"view",10} {"longest",9} {"controls",10} {"longest",9}");

      foreach ((string id, Shows found) in shows.OrderByDescending(entry => entry.Value.total))
      {
         line($"  {id,-20} {found.count,7} {found.view,10:0.0} {found.longest_view,9:0.0} {found.controls,10:0.0} {
            found.longest_controls,9:0.0}");
      }

      return text.ToString();
   }

   /// <summary>How long one panel took, over all the times it was shown.</summary>
   private sealed class Shows
   {
      public int count { get; private set; }

      public double view { get; private set; }

      public double longest_view { get; private set; }

      public double controls { get; private set; }

      public double longest_controls { get; private set; }

      public double total => view + controls;

      public void add(double new_view, double new_controls)
      {
         count++;
         view += new_view;
         controls += new_controls;
         longest_view = Math.Max(longest_view, new_view);
         longest_controls = Math.Max(longest_controls, new_controls);
      }
   }
}
