using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jade.App.Views;

/// <summary>The line below a view that says what just happened; its text goes away after a while.</summary>
public sealed class StatusLine
{
   /// <summary>How long a text stays, as in the Python editor.</summary>
   private static readonly TimeSpan SHOWN_FOR = TimeSpan.FromSeconds(6);

   private readonly DispatcherQueueTimer timer;

   /// <summary>An empty line.</summary>
   public StatusLine()
   {
      timer = text.DispatcherQueue.CreateTimer();
      timer.Interval = SHOWN_FOR;
      timer.IsRepeating = false;
      timer.Tick += (_, _) => text.Text = "";
   }

   /// <summary>The control to place.</summary>
   public TextBlock text { get; } = new() { TextTrimming = TextTrimming.CharacterEllipsis };

   /// <summary>Shows a text, for its full time also when another was there.</summary>
   /// <param name="message">the text</param>
   public void show(string message)
   {
      text.Text = message;
      timer.Stop();
      timer.Start();
   }
}
