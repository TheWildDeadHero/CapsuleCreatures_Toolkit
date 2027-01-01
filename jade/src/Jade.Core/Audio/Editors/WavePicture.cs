using Jade.Core.Compilers;
using Jade.Core.Drawing;
using Jade.Core.Panels;

namespace Jade.Core.Audio.Editors;

/// <summary>The curve of a sound. It is drawn again alone while the sound plays.</summary>
public sealed class WavePicture : Panel
{
   private const int WIDTH = 800;
   private const int HEIGHT = 150;
   private const int SAMPLE_PEAK = 127;

   private IReadOnlyList<int> levels = [];
   private int peak = 1;
   private int? loop;
   private double playhead = -1;
   private long revision;

   /// <inheritdoc/>
   public override string id => "wave";

   /// <inheritdoc/>
   public override string title => "Output";

   /// <summary>What is said while there is nothing to draw.</summary>
   public string empty_text { get; set; } = "No sample";

   /// <summary>How many levels are shown.</summary>
   public int count => levels.Count;

   /// <summary>Shows a curve.</summary>
   /// <param name="given">Its levels.</param>
   /// <param name="highest">The highest level there can be.</param>
   /// <param name="loop_start">Where its loop starts, or null.</param>
   public void show(IReadOnlyList<int> given, int highest = SAMPLE_PEAK, int? loop_start = null)
   {
      levels = given;
      peak = Math.Max(highest, 1);
      loop = loop_start;
      playhead = -1;
      revision++;
   }

   /// <summary>Marks a place from 0 to 1; -1 for none.</summary>
   public void mark(double place)
   {
      playhead = place;
      refresh();
   }

   /// <inheritdoc/>
   public override Node view()
   {
      return new Canvas(WIDTH, HEIGHT, (revision, empty_text, (int)(playhead * WIDTH)), draw)
      {
         key = "wave", checkered = false,
      };
   }

   private PixelImage draw()
   {
      const int MIDDLE = HEIGHT / 2;
      PixelImage image = AudioPictures.empty(WIDTH, HEIGHT);
      image.fill(0, MIDDLE, WIDTH, 1, AudioColors.GRID);

      if (levels.Count == 0)
      {
         image.say(empty_text);
         return image;
      }

      for (int x = 0; x < WIDTH; x++)
      {
         int first = (int)((long)x * levels.Count / WIDTH);
         int last = Math.Max((int)((x + 1L) * levels.Count / WIDTH), first + 1);
         int lowest = int.MaxValue;
         int highest = int.MinValue;

         for (int i = first; i < last; i++)
         {
            lowest = Math.Min(lowest, levels[i]);
            highest = Math.Max(highest, levels[i]);
         }

         int top = MIDDLE - highest * (MIDDLE - 1) / peak;
         int bottom = MIDDLE - lowest * (MIDDLE - 1) / peak;
         image.fill(x, top, 1, bottom - top + 1, AudioColors.of_track(0));
      }

      if (loop is int start)
      {
         image.dashes((int)((long)start * WIDTH / levels.Count), 0, HEIGHT, AudioColors.LOOP);
      }

      if (playhead >= 0)
      {
         image.fill((int)(playhead * WIDTH), 0, 2, HEIGHT, AudioColors.PLAYHEAD);
      }

      return image;
   }
}
