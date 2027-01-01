using Jade.Core.Assets.Images;
using Jade.Core.Assets.Sprites;
using Jade.Core.Compilers;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Editors;

/// <summary>The questions of an image import: size, fit, transparency and time.</summary>
public sealed class ImportForm : Panel
{
   private static readonly string[] fit_labels =
      ["Keep pixels 1:1 (centre, crop or pad)", "Scale to fit, sharp (pixel art)",
       "Scale to fit, smooth (reduce artwork)"];

   private static readonly string[] transparency_labels =
      ["Use the file's transparency", "Top-left pixel's color is transparent", "This color is transparent:"];

   private readonly bool asks_sprite;
   private readonly bool asks_time;

   /// <summary>Makes the form.</summary>
   /// <param name="first">The first image, whose size is proposed.</param>
   /// <param name="key">The key proposed for a new sprite, or null when the images go into one that exists.</param>
   /// <param name="asks_time">Whether the frames' time is asked.</param>
   public ImportForm(PixelImage first, string? key = null, bool asks_time = true)
   {
      asks_sprite = key is not null;
      this.key = key ?? "";
      this.asks_time = asks_time;
      size = SpriteSteps.smallest_size(first.w, first.h);
   }

   /// <inheritdoc/>
   public override string id => "import";

   /// <inheritdoc/>
   public override string title => "Import";

   /// <summary>The new sprite's key.</summary>
   public string key { get; private set; }

   /// <summary>The new sprite's size.</summary>
   public (int w, int h) size { get; private set; }

   /// <summary>How images of other sizes are fitted.</summary>
   public FitMode fit { get; private set; }

   /// <summary>Which pixels are transparent.</summary>
   public TransparencyMode transparency { get; private set; }

   /// <summary>The transparent color.</summary>
   public string color { get; private set; } = "#ff00ff";

   /// <summary>Display frames each image shows.</summary>
   public int duration { get; private set; } = SpriteSteps.DEFAULT_DURATION;

   /// <inheritdoc/>
   public override Node view()
   {
      return new Column(
         asks_sprite ? new TextField("Sprite key", key, text => set(() => key = text.Trim())) { live = true } : null,
         asks_sprite ? new Choice("Size", SpritePanel.SIZE_NAMES, SpriteSteps.SIZES.ToList().IndexOf(size),
                                  i => set(() => size = SpriteSteps.SIZES[i])) : null,
         new Choice("Other sizes", fit_labels, (int)fit, i => set(() => fit = (FitMode)i)),
         new Choice("Transparency", transparency_labels, (int)transparency,
                    i => set(() => transparency = (TransparencyMode)i)),
         new ColorField("Transparent color", color, text => set(() => color = text))
         {
            enabled = transparency == TransparencyMode.Color,
         },
         asks_time ? new Row(
            new NumberField("Each frame shows for (frames)", duration, 1, SpriteSteps.MAX_DURATION,
                            n => set(() => duration = (int)n)),
            new Label($"= {SpriteSteps.frames_to_ms(duration)} ms")) : null);
   }

   /// <summary>Makes an image ready for a sprite of a size.</summary>
   public PixelImage prepare(PixelImage image, int w, int h)
   {
      return ImageFit.prepare(image, w, h, fit, transparency, Color5.parse_rgb(color));
   }

   private void set(Action change)
   {
      change();
      refresh();
   }
}
