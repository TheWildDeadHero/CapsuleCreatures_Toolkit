using Jade.Core.Panels;

namespace Jade.Core.Assets.Animation.Editors;

/// <summary>Buttons and a slider that go through frames, also by themselves.</summary>
/// <param name="owner">The panel it belongs to.</param>
/// <param name="show">Shows another frame.</param>
internal sealed class FrameBar(Panel owner, Action show)
{
   private const int TICK_MS = 16;

   private IDisposable? timer;

   /// <summary>The frame shown.</summary>
   public int frame { get; private set; }

   /// <summary>The first frame.</summary>
   public int first { get; private set; }

   /// <summary>The last one.</summary>
   public int last { get; private set; }

   /// <summary>Whether it runs.</summary>
   public bool is_playing => timer is not null;

   /// <summary>Sets the frames there are; the one shown stays when it is among them.</summary>
   public void set_range(int first, int last)
   {
      (this.first, this.last) = (first, Math.Max(first, last));
      frame = Math.Clamp(frame, this.first, this.last);
   }

   /// <summary>Sets the frames there are and the one to show, for a view that is being made.</summary>
   public void set_range(int first, int last, int frame)
   {
      this.frame = frame;
      set_range(first, last);
   }

   /// <summary>Shows a frame.</summary>
   public void go_to(int number)
   {
      int next = Math.Clamp(number, first, last);

      if (next != frame)
      {
         frame = next;
         show();
      }
   }

   /// <summary>Stops.</summary>
   public void stop()
   {
      timer?.Dispose();
      timer = null;
   }

   /// <summary>The bar.</summary>
   /// <param name="word">What a frame is called.</param>
   public Row view(string word = "frame")
   {
      return new Row(
         new Button("|<", () => go_to(first)) { tip = "First frame" },
         new Button("<", () => go_to(frame - 1)) { tip = "Previous frame" },
         new Button(">", () => go_to(frame + 1)) { tip = "Next frame" },
         new Toggle(is_playing ? "Pause" : "Play", is_playing, play)
         {
            key = "play", tip = "Play the frames in turn (again to pause)",
         },
         new Slider(null, frame, first, last, go_to) { key = "frames", weight = 1 },
         new NumberField(word, frame, first, last, number => go_to((int)number)) { key = "frame" });
   }

   private void play(bool on)
   {
      if (!on)
      {
         stop();
      }
      else
      {
         if (frame >= last)
         {
            go_to(first);
         }

         timer ??= owner.host.repeat(TimeSpan.FromMilliseconds(TICK_MS), tick);
      }

      owner.refresh();
   }

   private void tick()
   {
      if (frame >= last)
      {
         stop();
         owner.refresh();
         return;
      }

      go_to(frame + 1);
   }
}
