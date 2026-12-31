using System.Diagnostics;

namespace Jade.Core.Panels;

/// <summary>Measures how long panels take to show, while someone listens.</summary>
public static class ViewTimes
{
   /// <summary>Told after each time a panel was shown: the panel, the time it took to say what it shows, and the time
   /// its controls took to follow.</summary>
   public static event Action<Panel, TimeSpan, TimeSpan>? measured;

   /// <summary>Shows a panel.</summary>
   /// <param name="panel">The panel.</param>
   /// <param name="show">Brings its controls to what it shows.</param>
   public static void show(Panel panel, Action<Node> show)
   {
      long start = Stopwatch.GetTimestamp();
      Node view = panel.view();
      long middle = Stopwatch.GetTimestamp();
      show(view);
      measured?.Invoke(panel, Stopwatch.GetElapsedTime(start, middle), Stopwatch.GetElapsedTime(middle));
   }
}
