using Jade.Core.Battles;
using Jade.Core.Battles.Previews;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>Plays how a presenter enters and leaves, as the engine does it.</summary>
/// <param name="panel">The presenters' panel.</param>
internal sealed class PresenterStage(BattlePanel panel)
{
   private const int HOLD_FRAMES = 30;
   private const int FRAME_MILLISECONDS = 17;
   private const double ZOOM = 2;
   private const string ENTER_AND_EXIT = "Enter, then exit";

   private static readonly (byte r, byte g, byte b) presenter = (0xE0, 0x70, 0x50);
   private static readonly (int w, int h) unknown_size = (32, 32);

   private static readonly OrderedDictionary<string, string[]> cues = new()
   {
      ["Enter"] = [PresenterPreview.ENTER], ["Exit"] = [PresenterPreview.EXIT], ["Return"] = [PresenterPreview.RETURN],
      [ENTER_AND_EXIT] = [PresenterPreview.ENTER, PresenterPreview.EXIT],
   };

   private string cue = "Enter";
   private string? format;
   private int side = PresenterPreview.FOE_SIDE;
   private int frame;
   private IDisposable? timer;

   /// <summary>Stops playing.</summary>
   public void stop()
   {
      timer?.Dispose();
      timer = null;
   }

   /// <summary>The stage and its buttons.</summary>
   public Node node(BattleProject battle, string name, JsonObject entry)
   {
      if (battle.compile() is not { battle: BattleInfo compiled } || !compiled.names["presenters"].Contains(name))
      {
         return Fields.note($"(no preview: {battle.compile().problem})");
      }

      List<string> formats = [.. compiled.names["formats"]];
      format = format is not null && formats.Contains(format) ? format : formats.FirstOrDefault();

      if (format is null)
      {
         return Fields.note("(no preview: there is no format)");
      }

      FormatInfo place = compiled.formats[formats.IndexOf(format)];
      side = Math.Min(side, place.sides - 1);
      List<(PresenterPlace place, string caption)> frames;

      try
      {
         frames = track(battle, compiled, name, entry);
      }
      catch (DocumentError error)
      {
         return Fields.note($"(no preview: {error.Message})");
      }

      frame = Math.Min(frame, frames.Count - 1);
      (PresenterPlace now, string caption) = frames[frame];
      return Fields.column(
         new Label("Preview (as the engine's presenter_view plays it)"),
         Fields.row(Fields.choice("Format", formats, format, value => then(() => format = value)),
                    Fields.number("side", (long)side, 0, place.sides - 1, value => then(() => side = (int)value)),
                    Fields.choice(null, cues.Keys, cue, value => then(() => cue = value)),
                    timer is null ? new Button("Play", () => play(frames.Count))
                       : new Button("Stop", () => then(stop))),
         new Canvas(PresenterPreview.SCREEN_WIDTH, PresenterPreview.SCREEN_HEIGHT, (battle.revisions, format, side, cue,
                                                                                    frame, name),
                    () => paint(place, now, size_of(battle, entry) ?? unknown_size))
         { zoom = ZOOM, key = "stage" }, Fields.note(caption));
   }

   private List<(PresenterPlace, string)> track(BattleProject battle, BattleInfo compiled, string name,
                                                JsonObject entry)
   {
      List<(PresenterPlace, string)> frames = [];
      (int w, int h)? known = size_of(battle, entry);
      string note = known is not null || entry.text("sprite") is not string sprite ? ""
         : $"  ({sprite} is not in the game's assets: size guessed)";

      foreach (string one in cues[cue])
      {
         List<PresenterPlace> places = PresenterPreview.track(compiled, name, format, side, one, known ?? unknown_size);
         frames.AddRange(places.Select(place => (place, $"{one} {place.frame}/{places[^1].frame}{note}")));
         frames.AddRange(Enumerable.Repeat(frames[^1], HOLD_FRAMES));
      }

      return frames;
   }

   private static (int w, int h)? size_of(BattleProject battle, JsonObject entry)
   {
      return entry.text("sprite") is string sprite && PresenterSprites.of(battle).TryGetValue(sprite,
                                                                                              out (int, int) size)
         ? size : null;
   }

   private void play(int count)
   {
      frame = 0;
      timer = panel.host.repeat(TimeSpan.FromMilliseconds(FRAME_MILLISECONDS), () =>
      {
         if (++frame >= count - 1)
         {
            stop();
         }

         panel.refresh();
      });
      panel.refresh();
   }

   private void then(Action change)
   {
      stop();
      frame = 0;
      change();
      panel.refresh();
   }

   private static PixelImage paint(FormatInfo format, PresenterPlace now, (int w, int h) size)
   {
      PixelImage image = StageDrawing.of(format.layout.Select(one => ((long)one.x, (long)one.y)),
                                         format.stands.Select(one => ((long)one.x, (long)one.y)));
      StageDrawing.fill(image, now.x, now.y, size.w, size.h, presenter, now.weight);
      return image;
   }
}
