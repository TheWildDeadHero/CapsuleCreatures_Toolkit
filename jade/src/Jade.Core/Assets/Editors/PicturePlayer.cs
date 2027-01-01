using System.Diagnostics;
using Jade.Core.Assets.Sprites;
using Jade.Core.Compilers;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Editors;

/// <summary>One picture of a player.</summary>
/// <param name="label">What it shows, or null.</param>
/// <param name="picture">The picture in a display frame, or null for none.</param>
public sealed record PlayerView(string? label, Func<long, PixelImage?> picture);

/// <summary>Plays pictures at the speed of the handheld's screen. It refreshes alone, so the panel around it rests.
/// </summary>
public sealed class PicturePlayer : Panel
{
   private const int HALF_SPEED = 2;
   private const int TICK_MS = 16;

   private readonly Stopwatch clock = new();
   private IDisposable? timer;
   private long revision;
   private long frame;

   /// <inheritdoc/>
   public override string id => "player";

   /// <inheritdoc/>
   public override string title => "Player";

   /// <summary>The pictures, next to each other.</summary>
   public IReadOnlyList<PlayerView> views { get; private set; } = [];

   /// <summary>What is said about a display frame.</summary>
   public Func<long, string>? describe { get; set; }

   /// <summary>How large a pixel is.</summary>
   public int zoom { get; private set; } = 1;

   /// <summary>The largest zoom, or null when the player has a fixed one.</summary>
   public int? highest_zoom { get; init; }

   /// <summary>The help of the choice of half speed, or null when there is none.</summary>
   public string? half_speed_tip { get; init; }

   /// <summary>Whether the pictures run.</summary>
   public bool is_playing => timer is not null;

   /// <summary>Whether they run at half speed.</summary>
   public bool is_slow { get; private set; }

   /// <summary>The display frame on show.</summary>
   public long shown => frame;

   /// <summary>Makes a player with a starting zoom.</summary>
   public static PicturePlayer with_zoom(int zoom, int? highest = null, string? half_speed_tip = null)
   {
      return new PicturePlayer { zoom = zoom, highest_zoom = highest, half_speed_tip = half_speed_tip };
   }

   /// <summary>Gives the player other pictures; a running one goes on.</summary>
   public void show_views(params IReadOnlyList<PlayerView> given)
   {
      views = given;
      revision++;
   }

   /// <summary>Shows a display frame.</summary>
   public void show_frame(long at)
   {
      frame = at;
      revision++;
      refresh();
   }

   /// <inheritdoc/>
   public override Node view()
   {
      List<Node?> pictures = views.Select((shown_view, i) =>
      {
         PixelImage? picture = shown_view.picture(frame);
         Node content = picture is null
            ? new Label("")
            : new Canvas(picture.w, picture.h, (revision, i), () => picture) { zoom = zoom, key = $"view {i}" };
         return (Node?)(shown_view.label is null ? content : new Column(new Label(shown_view.label), content));
      }).ToList();
      return new Column(
         new Row(pictures),
         new Row(
            new Toggle(is_playing ? "Pause" : "Play", is_playing, play) { key = "play" },
            highest_zoom is not int highest ? null : new NumberField("Zoom", zoom, 1, highest, set_zoom),
            half_speed_tip is null ? null : new Check("Half speed", is_slow, on =>
            {
               is_slow = on;
               refresh();
            }) { tip = half_speed_tip }),
         describe is null ? null : new Label(describe(frame)) { key = "position" });
   }

   /// <summary>Starts or stops.</summary>
   public void play(bool on)
   {
      if (!on)
      {
         stop();
         return;
      }

      clock.Restart();
      timer ??= host.repeat(TimeSpan.FromMilliseconds(TICK_MS), tick);
      refresh();
   }

   /// <inheritdoc/>
   public override void stop()
   {
      if (timer is not null)
      {
         timer.Dispose();
         timer = null;
         refresh();
      }
   }

   private void tick()
   {
      long passed = SpriteSteps.ms_to_frames(clock.ElapsedMilliseconds);
      show_frame(is_slow ? passed / HALF_SPEED : passed);
   }

   private void set_zoom(double value)
   {
      zoom = (int)value;
      refresh();
   }
}
