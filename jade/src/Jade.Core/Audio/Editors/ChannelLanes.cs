using Jade.Core.Audio.Playback;
using Jade.Core.Compilers;
using Jade.Core.Drawing;
using Jade.Core.Panels;

namespace Jade.Core.Audio.Editors;

/// <summary>Pictures with a lane for each channel: what a render did, and how two sounds share the channels.</summary>
/// <param name="pick">Told the position in the render's frames of a click, or null.</param>
public sealed class ChannelLanes(Action<int>? pick = null) : Panel
{
   private const int LANE = 16;
   private const int LABEL = 52;
   private const double FRAME_WIDTH = 2;
   private const double PAIR_FRAME_WIDTH = 3;
   private const int INSET = 2;
   private const int TEXT_INSET = 4;
   private const int FULL_ENVELOPE = 255;
   private const int FULL_TONE = 15;
   private const int UNCHANGED = 100;
   private const int SHADE = 18;

   private SoundRender? heard;
   private SoundPair? pair;
   private int player;
   private int zoom;
   private int marked = -1;
   private PixelImage? drawn;
   private long revision;

   /// <inheritdoc/>
   public override string id => "lanes";

   /// <inheritdoc/>
   public override string title => "Channels";

   /// <summary>What is said while there is nothing to show.</summary>
   public string empty_text { get; init; } = "";

   /// <summary>Shows a render; the tracks of one player get their colors.</summary>
   public void show(SoundRender? render, int own_player)
   {
      heard = render;
      player = own_player;
      marked = -1;
      forget();
   }

   /// <summary>Shows two sounds, whole.</summary>
   public void show(SoundPair? sounds)
   {
      pair = sounds;
      zoom = AudioColors.position_of((AudioColors.FIT_WIDTH - LABEL) / (Math.Max(frames, 1) * PAIR_FRAME_WIDTH));
      forget();
   }

   /// <summary>Marks a frame of the render by its position; -1 for none.</summary>
   public void mark(int position)
   {
      if (marked != position)
      {
         marked = position;
         refresh();
      }
   }

   /// <inheritdoc/>
   public override Node view()
   {
      int lanes = pair?.channels.Count ?? heard?.frames[0].channels.Count ?? 0;
      int w = lanes == 0 ? AudioColors.FIT_WIDTH : LABEL + (int)(frames * frame_width) + 1;
      int h = Math.Max(lanes, 1) * LANE;
      return new Column(
         AudioColors.zoom_slider(zoom, position =>
         {
            zoom = position;
            forget();
            refresh();
         }),
         new Scroll(new Canvas(w, h, (revision, marked), () => paint(w, h))
         {
            key = "lanes", checkered = false, pointer = input =>
            {
               int at = (int)((input.x - LABEL) / frame_width);

               if (input.phase == PointerPhase.Press && input.x >= LABEL && at < frames)
               {
                  pick?.Invoke(at);
               }
            },
         }) { weight = 1 });
   }

   private int frames => pair?.playing.Count ?? heard?.frames.Count ?? 0;

   private double frame_width
   {
      get
      {
         double wanted = (pair is null ? FRAME_WIDTH : PAIR_FRAME_WIDTH) * AudioColors.zoom_of(zoom);
         return Math.Min(wanted, (AudioColors.WIDEST - LABEL) / (double)Math.Max(frames, 1));
      }
   }

   private int x_of(int position) => LABEL + (int)(position * frame_width);

   private void forget()
   {
      drawn = null;
      revision++;
   }

   private PixelImage paint(int w, int h)
   {
      drawn ??= draw(w, h);

      if (marked < 0)
      {
         return drawn;
      }

      PixelImage image = new(w, h, [.. drawn.rgba]);
      image.fill(x_of(marked), 0, 2, h, AudioColors.PLAYHEAD);
      return image;
   }

   private PixelImage draw(int w, int h)
   {
      PixelImage image = AudioPictures.empty(w, h);

      if (pair is not null)
      {
         draw_labels(image, pair.channels);
         draw_pair(image, pair);
      }
      else if (heard is not null)
      {
         draw_labels(image, [.. heard.frames[0].channels.Select(c => c.index)]);
         draw_render(image, heard);
      }
      else
      {
         image.say(empty_text);
      }

      return image;
   }

   private static void draw_labels(PixelImage image, IReadOnlyList<int> channels)
   {
      foreach ((int row, int channel) in channels.Index())
      {
         image.write(INSET, row * LANE + TEXT_INSET, $"ch {channel}", AudioColors.TEXT);
         image.fill(LABEL, (row + 1) * LANE - 1, image.w, 1, AudioColors.GRID);
      }
   }

   private void draw_render(PixelImage image, SoundRender render)
   {
      foreach ((int at, SoundFrame frame) in render.frames.Index())
      {
         foreach ((int row, ChannelState channel) in frame.channels.Index().Where(c =>
            c.Item is { is_on: true, track: > 0 }))
         {
            (int owner, int track) = render.owners[channel.track - 1];
            int full = channel.index >= SoundCore.TONES_FIRST ? FULL_TONE : FULL_ENVELOPE;
            int height = Math.Max(1, (LANE - INSET) * Math.Min(channel.level, full) / full);
            image.fill(x_of(at), (row + 1) * LANE - 1 - height, bar_width(at), height,
                       owner == player ? AudioColors.of_track(track) : AudioColors.OTHER);
         }
      }
   }

   private void draw_pair(PixelImage image, SoundPair sounds)
   {
      for (int at = 0; at < sounds.playing.Count; at++)
      {
         for (int row = 0; row < sounds.channels.Count; row++)
         {
            if (sounds.owner(at, row) is TrackOwner own)
            {
               image.fill(x_of(at), row * LANE + 1, bar_width(at), LANE - INSET,
                          AudioColors.darker(AudioColors.of_track(own.sound), UNCHANGED + SHADE * own.track));
            }
         }
      }

      image.dashes(x_of(sounds.delay), 0, image.h, AudioColors.TEXT);

      foreach (ChannelTheft theft in sounds.thefts)
      {
         int row = Math.Max(0, sounds.channels.ToList().IndexOf(theft.channel));
         image.frame(x_of(theft.frame) - INSET, row * LANE, INSET * 2 + 1, LANE - 1, AudioColors.STEAL);
      }
   }

   private int bar_width(int at) => Math.Max(1, x_of(at + 1) - x_of(at));
}
