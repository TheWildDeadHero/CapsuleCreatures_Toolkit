using Jade.Core.Compilers;
using Jade.Core.Compilers.Audio;
using Jade.Core.Drawing;
using Jade.Core.Panels;

namespace Jade.Core.Audio.Editors;

/// <summary>A song's notes: keys upwards, time to the right. It is drawn again alone while the song plays.</summary>
/// <param name="pick">Told the tick of a click, or null.</param>
public sealed class NoteRoll(Action<int>? pick = null) : Panel
{
   private const double TICK_WIDTH = 2;
   private const int KEY_HEIGHT = 5;
   private const int MARGIN = 34;
   private const int FEWEST_KEYS = 24;
   private const int BAR_BEATS = 4;
   private const int BEAT = SongView.TICKS_PER_BEAT;
   private const int LABEL_INSET = 2;
   private const int DASH = 4;

   private SongView? song;
   private HashSet<int> silent = [];
   private int zoom;
   private long playhead = -1;
   private int lowest = AudioRules.DEFAULT_KEY - FEWEST_KEYS / 2;
   private int highest = AudioRules.DEFAULT_KEY + FEWEST_KEYS / 2;
   private PixelImage? drawn;
   private long revision;

   /// <inheritdoc/>
   public override string id => "roll";

   /// <inheritdoc/>
   public override string title => "Timeline";

   /// <summary>The tick that is marked, or -1.</summary>
   public long marked => playhead;

   /// <summary>Shows a song, whole.</summary>
   public void show(SongView? view)
   {
      song = view;
      playhead = -1;
      List<int> keys = [.. (view?.tracks ?? []).SelectMany(t => t.notes).Select(n => n.played)];

      if (keys.Count > 0)
      {
         int padding = Math.Max(0, FEWEST_KEYS - (keys.Max() - keys.Min())) / 2;
         lowest = Math.Max(0, keys.Min() - padding - 1);
         highest = Math.Min(SongFormat.MAX_KEY, keys.Max() + padding + 1);
      }

      if (view is not null)
      {
         zoom = AudioColors.position_of((AudioColors.FIT_WIDTH - MARGIN) / ((view.length + BEAT) * TICK_WIDTH));
      }

      forget();
   }

   /// <summary>Shows some tracks faintly.</summary>
   public void mute(IEnumerable<int> tracks)
   {
      silent = [.. tracks];
      forget();
   }

   /// <summary>Marks a tick; -1 for none.</summary>
   public void mark(long tick)
   {
      if (tick != playhead)
      {
         playhead = tick;
         refresh();
      }
   }

   /// <inheritdoc/>
   public override Node view()
   {
      int w = (int)x_of(length + BEAT) + 1;
      int h = (highest - lowest + 1) * KEY_HEIGHT;
      return new Column(
         AudioColors.zoom_slider(zoom, position =>
         {
            zoom = position;
            forget();
            refresh();
         }),
         new Scroll(new Canvas(w, h, (revision, playhead), () => paint(w, h))
         {
            key = "notes", checkered = false, pointer = input =>
            {
               if (input.phase == PointerPhase.Press && input.x >= MARGIN)
               {
                  pick?.Invoke((int)((input.x - MARGIN) / tick_width));
               }
            },
         }) { weight = 1 });
   }

   private long length => song?.length ?? 0;

   private double tick_width
   {
      get
      {
         return Math.Min(TICK_WIDTH * AudioColors.zoom_of(zoom),
                         (AudioColors.WIDEST - MARGIN) / (double)(length + BEAT));
      }
   }

   private double x_of(double tick) => MARGIN + tick * tick_width;

   private int y_of(int key) => (highest - key) * KEY_HEIGHT;

   private void forget()
   {
      drawn = null;
      revision++;
   }

   private PixelImage paint(int w, int h)
   {
      drawn ??= draw(w, h);

      if (playhead < 0)
      {
         return drawn;
      }

      PixelImage image = new(w, h, [.. drawn.rgba]);
      image.fill((int)x_of(playhead), 0, 2, h, AudioColors.PLAYHEAD);
      return image;
   }

   private PixelImage draw(int w, int h)
   {
      PixelImage image = new(w, h);
      image.fill(0, 0, w, h, AudioColors.BACKGROUND);

      foreach (int key in Enumerable.Range(lowest, highest - lowest + 1).Where(k => k % SongFormat.OCTAVE == 0))
      {
         image.fill(MARGIN, y_of(key) + KEY_HEIGHT - 1, w, 1, AudioColors.GRID);
         image.write(LABEL_INSET, y_of(key) - LABEL_INSET, SongFormat.key_name(key), AudioColors.TEXT);
      }

      for (long tick = 0; song is not null && tick <= length; tick += BEAT)
      {
         image.fill((int)x_of(tick), 0, 1, h, tick % (BEAT * BAR_BEATS) == 0 ? AudioColors.TEXT : AudioColors.GRID);
      }

      foreach (SongNote note in (song?.tracks ?? []).SelectMany(t => t.notes))
      {
         (byte, byte, byte) color = AudioColors.of_track(note.track);
         int left = (int)x_of(note.tick);
         int right = (int)x_of(note.tick + Math.Max(note.length, 1));
         image.fill(left, y_of(note.played) + 1, Math.Max(right - left - 1, 1), KEY_HEIGHT - 1,
                    silent.Contains(note.track) ? AudioColors.faint(color) : color);
      }

      foreach (long tick in (song?.tracks ?? []).Select(t => t.loop_tick).OfType<long>())
      {
         image.dashes((int)x_of(tick), 0, h, AudioColors.LOOP, DASH);
      }

      return image;
   }
}
