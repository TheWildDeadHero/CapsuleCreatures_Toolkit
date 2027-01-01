using Jade.Core.Compilers;
using Jade.Core.Drawing;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Animation.Editors;

/// <summary>Draws a script's run: a row for each lane, a bar for each visual, a mark for each command.</summary>
internal sealed class AnimTimeline
{
   private const int LABEL_WIDTH = 72;
   private const int FRAME_WIDTH = 6;
   private const int ROW_HEIGHT = 14;
   private const int RULER_HEIGHT = 16;
   private const int RULER_STEP = 10;
   private const int INSET = 2;
   private const int TEXT_INSET = 3;

   /// <summary>Frames drawn at once: a picture has a largest width.</summary>
   private const int FRAMES_SHOWN = 2000;

   private static readonly (byte, byte, byte) paper = (255, 255, 255);
   private static readonly (byte, byte, byte) ink = (32, 32, 32);
   private static readonly (byte, byte, byte) rule = (200, 200, 200);
   private static readonly (byte, byte, byte) cursor = (220, 0, 0);
   private static readonly (byte, byte, byte) error = (192, 48, 48);

   private static readonly Dictionary<string, (byte r, byte g, byte b)> colors = new()
   {
      ["sprites"] = (64, 128, 224), ["tasks"] = (48, 168, 96), ["sound"] = (200, 120, 32), ["bg"] = (144, 80, 192),
      ["control"] = (110, 110, 110), ["game"] = (200, 56, 56),
   };

   private readonly AnimRun run;
   private readonly List<(string lane, int row)> rows = [];
   private readonly List<(string lane, int row)> places = [];

   /// <summary>Lays a run out.</summary>
   public AnimTimeline(AnimRun run)
   {
      this.run = run;
      places.AddRange(run.visuals.Select(visual => (visual.lane, 0)));

      foreach (string lane in AnimScripts.LANES)
      {
         // Visuals of a lane that live at the same time stand in rows of their own.
         List<int> ends = [];

         foreach ((int i, AnimVisual visual) in run.visuals.Index().Where(entry => entry.Item.lane == lane))
         {
            int row = ends.FindIndex(end => end <= visual.made);

            if (row < 0)
            {
               row = ends.Count;
               ends.Add(0);
            }

            ends[row] = end_of(visual);
            places[i] = (lane, row);
         }

         rows.AddRange(Enumerable.Range(0, Math.Max(1, ends.Count)).Select(row => (lane, row)));
      }
   }

   /// <summary>The picture; a click picks a frame.</summary>
   public Canvas view(int frame, Action<int> pick)
   {
      int first = frame / FRAMES_SHOWN * FRAMES_SHOWN;
      int count = Math.Min(FRAMES_SHOWN, run.states.Count - first);
      int w = LABEL_WIDTH + (count + 1) * FRAME_WIDTH;
      int h = RULER_HEIGHT + rows.Count * ROW_HEIGHT + 1;
      return new Canvas(w, h, (run, frame), () => draw(w, h, first, count, frame))
      {
         key = "timeline", tip = "Click a frame to show it", pointer = input =>
         {
            if (input is { phase: PointerPhase.Press, x: >= LABEL_WIDTH })
            {
               pick(Math.Min(run.states.Count - 1, first + (input.x - LABEL_WIDTH) / FRAME_WIDTH));
            }
         },
      };
   }

   private PixelImage draw(int w, int h, int first, int count, int frame)
   {
      PixelImage image = new(w, h);
      int x_of(int number) => LABEL_WIDTH + (number - first) * FRAME_WIDTH;
      image.fill(0, 0, w, h, paper);

      for (int at = first; at < first + count; at += RULER_STEP)
      {
         image.write(x_of(at), TEXT_INSET, $"{at}", ink);
      }

      foreach ((string lane, int row) in rows)
      {
         image.fill(0, y_of(lane, row), w, 1, rule);
      }

      draw_visuals(image, x_of);
      draw_events(image, x_of);

      foreach (AnimState state in run.states.Where(state => state.error.Length > 0))
      {
         image.fill(x_of(state.frame), 0, FRAME_WIDTH, RULER_HEIGHT, error);
      }

      // The lanes' names last: bars from frames before the first one end under them.
      image.fill(0, RULER_HEIGHT + 1, LABEL_WIDTH - 1, h, paper);

      foreach (string lane in AnimScripts.LANES)
      {
         image.write(0, y_of(lane, 0) + TEXT_INSET, lane, ink);
      }

      image.fill(x_of(frame) + FRAME_WIDTH / INSET, 0, 1, h, cursor);
      return image;
   }

   private void draw_visuals(PixelImage image, Func<int, int> x_of)
   {
      foreach ((int i, AnimVisual visual) in run.visuals.Index())
      {
         (byte r, byte g, byte b) = colors[visual.lane];
         int left = x_of(visual.made);
         int right = x_of(end_of(visual) + 1);
         int top = y_of(places[i].lane, places[i].row) + 1;
         image.fill(left, top, right - left, ROW_HEIGHT - 1, (lighter(r), lighter(g), lighter(b)));
         image.frame(left, top, right - left, ROW_HEIGHT - 1,
                     ((byte)(r / INSET), (byte)(g / INSET), (byte)(b / INSET)));
         image.write(left + TEXT_INSET, top + TEXT_INSET, visual.name, ink, right - 1);
      }
   }

   private void draw_events(PixelImage image, Func<int, int> x_of)
   {
      // Visuals have their bars, and a wait's mark on every frame would hide the others.
      foreach (AnimEvent done in run.events.Where(e => e.lane is not ("sprites" or "tasks") && e.name != "wait_visual"))
      {
         image.fill(x_of(done.frame) + 1, y_of(done.lane, 0) + INSET, FRAME_WIDTH - INSET, ROW_HEIGHT - INSET,
                    colors[done.lane]);
      }
   }

   private int y_of(string lane, int row) => RULER_HEIGHT + rows.IndexOf((lane, row)) * ROW_HEIGHT;

   private int end_of(AnimVisual visual) => visual.finished ?? run.states.Count;

   private static byte lighter(byte channel) => (byte)((channel + byte.MaxValue) / INSET);
}
