using Jade.Core.Assets.Editors;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Drawing;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Animation.Editors;

/// <summary>Previews an effect that changes a screen register on every line.</summary>
public sealed class ScanlinePanel : AssetPanel
{
   private const int ZOOM = 2;
   private const int MOST_FRAMES = 1000;
   private const int USUAL_FRAMES = 60;
   private const int PLOT_WIDTH = 96;
   private const int LEFT_WEIGHT = 3;
   private const int MIDDLE_WEIGHT = 5;
   private const int RIGHT_WEIGHT = 3;

   private static readonly TableColumn[] columns = [new("Line"), new("Value"), new("Meaning")];
   private static readonly (byte, byte, byte) paper = (255, 255, 255);
   private static readonly (byte, byte, byte) axis = (160, 160, 160);
   private static readonly (byte, byte, byte) curve = (32, 96, 200);

   private readonly FrameBar bar;
   private ScanlineEffect effect = new();
   private List<int[]> tables = [];
   private List<string> problems = [];
   private int frames = USUAL_FRAMES;

   /// <summary>Makes the panel.</summary>
   public ScanlinePanel(AssetsPage page) : base(page)
   {
      bar = new FrameBar(this, refresh);
      make();
   }

   /// <inheritdoc/>
   public override string id => "anim_scanline";

   /// <inheritdoc/>
   public override string title => "Scanline effects";

   /// <inheritdoc/>
   public override void stop() => bar.stop();

   /// <inheritdoc/>
   protected override Node content()
   {
      int[]? table = tables.ElementAtOrDefault(bar.frame);
      return new Split(true, settings(), new Column(
         table is null ? new Label("") { weight = 1 }
            : new Scroll(show(ScanlineEffect.draw(effect.register, table), ZOOM, (effect, bar.frame), "picture"))
            {
               weight = 1,
            },
         bar.view()) { weight = MIDDLE_WEIGHT }, table_view(table));
   }

   private Column settings()
   {
      return new Column(
         new Choice("Register", ScanlineEffect.REGISTERS.Values.ToList(),
                    ScanlineEffect.REGISTERS.IndexOf(effect.register),
                    i =>
                    {
                       string register = ScanlineEffect.REGISTERS.GetAt(i).Key;
                       set(effect with { register = register, source = ScanlineEffect.usual_source(register) });
                    }),
         new Choice("Table", ScanlineEffect.SOURCES.Values.ToList(), ScanlineEffect.SOURCES.IndexOf(effect.source),
                    i => set(effect with { source = ScanlineEffect.SOURCES.GetAt(i).Key })),
         field("First line", effect.start_line, 0, ScanlineEffect.LINES, ScanlineEffect.WAVE,
               n => effect with { start_line = n }),
         field("Line after the last", effect.end_line, 0, ScanlineEffect.LINES, ScanlineEffect.WAVE,
               n => effect with { end_line = n }),
         field("Frequency", effect.frequency, 1, byte.MaxValue, ScanlineEffect.WAVE, n =>
               effect with { frequency = n }),
         field("Amplitude", effect.amplitude, 0, byte.MaxValue, ScanlineEffect.WAVE, n =>
               effect with { amplitude = n }),
         field("Delay", effect.delay, 0, byte.MaxValue, ScanlineEffect.WAVE, n => effect with { delay = n }),
         field("Base value", effect.start, -ScanlineEffect.LAYER_SIZE, ScanlineEffect.LAYER_SIZE, ScanlineEffect.WAVE,
               n => effect with { start = n }),
         field("Period", effect.period, 1, ScanlineEffect.LAYER_SIZE, ScanlineEffect.RAMP, n =>
               effect with { period = n }),
         field("Lines a frame", effect.speed, -ScanlineEffect.LAYER_SIZE, ScanlineEffect.LAYER_SIZE,
               ScanlineEffect.RAMP,
               n => effect with { speed = n }),
         field("First radius", effect.radius, 0, ScreenPicture.WIDTH, ScanlineEffect.DIAMOND,
               n => effect with { radius = n }),
         field("Radius a frame", effect.growth, -ScreenPicture.WIDTH, ScreenPicture.WIDTH, ScanlineEffect.DIAMOND,
               n => effect with { growth = n }),
         new NumberField("Frames", frames, 1, MOST_FRAMES, n =>
         {
            frames = (int)n;
            set(effect);
         }),
         new Label(string.Join('\n', problems), TextStyle.Error) { key = "problems" }) { weight = LEFT_WEIGHT };
   }

   private NumberField field(string label, int value, int lowest, int highest, string source,
                             Func<int, ScanlineEffect> change)
   {
      return new NumberField(label, value, lowest, highest, n =>
                             set(change((int)n))) { enabled = effect.source == source };
   }

   private Split table_view(int[]? table)
   {
      List<IReadOnlyList<TableCell>> rows = (table ?? []).Select((value, y) => (IReadOnlyList<TableCell>)
      [
         y < ScreenPicture.HEIGHT ? $"{y}" : $"{y} (not shown)", value < 0 ? $"-0x{-value:x3}" : $"0x{value:x4}",
         meaning(value),
      ]).ToList();
      return new Split(false, new Table(columns, rows) { key = "table", weight = ZOOM },
                       table is null ? new Label("") { weight = 1 } : new Scroll(plot(table)) { weight = 1 })
      {
         weight = RIGHT_WEIGHT,
      };
   }

   private bool is_scroll => effect.register is "bg_x" or "bg_y";

   private string meaning(int value)
   {
      (int high, int low) = (value >> ScanlineEffect.HIGH_SHIFT, value & ScanlineEffect.LOW_MASK);
      return is_scroll ? $"scroll {(short)value}"
         : effect.register == "win0_h" ? low > high ? $"x {high} to {low}" : "closed" : $"eva {low}, evb {high}";
   }

   /// <summary>The values as a curve, a line of the screen for each row.</summary>
   private Canvas plot(int[] table)
   {
      List<int> values = table.Take(ScreenPicture.HEIGHT)
                              .Select(v => is_scroll ? (short)v : v & ScanlineEffect.LOW_MASK).ToList();
      return new Canvas(PLOT_WIDTH, ScanlineEffect.LINES, (effect, bar.frame), () =>
      {
         PixelImage image = new(PLOT_WIDTH, ScanlineEffect.LINES);
         int low = Math.Min(0, values.Min());
         int span = Math.Max(1, Math.Max(0, values.Max()) - low);
         int x_of(int value) => (value - low) * (PLOT_WIDTH - 1) / span;
         image.fill(0, 0, image.w, image.h, paper);
         image.fill(x_of(0), 0, 1, image.h, axis);

         for (int y = 1; y < values.Count; y++)
         {
            image.line(x_of(values[y - 1]), y - 1, x_of(values[y]), y, curve);
         }

         return image;
      }) { key = "plot" };
   }

   private void set(ScanlineEffect changed)
   {
      effect = changed;
      make();
      refresh();
   }

   private void make()
   {
      problems = effect.problems();
      tables = problems.Count == 0 ? effect.tables(frames) : [];
      bar.set_range(0, Math.Max(0, tables.Count - 1));
   }
}
