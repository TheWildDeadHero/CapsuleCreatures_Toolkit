using Agate.App.Controls;
using Agate.Painting;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Agate.App.Maps;

/// <summary>The border pattern, and the settings of the whole map.</summary>
internal sealed class BorderPane : Window
{
   private const int WIDTH_LABEL = 38;
   private const int HEIGHT_LABEL = 42;

   private readonly BorderView border;
   private readonly Label w_label;
   private readonly NumberBox border_w;
   private readonly Label h_label;
   private readonly NumberBox border_h;
   private readonly Button backdrop;
   private readonly Button trim;
   private readonly CheckBox every_metatile;
   private MapSession? session;

   /// <summary>Creates the pane.</summary>
   public BorderPane(Element parent, Tips tips) : base(parent)
   {
      border = new BorderView(this);
      w_label = new Label(this, "Width");
      border_w = new NumberBox(this, 1, MapFormat.MAX_BORDER_SIZE);
      h_label = new Label(this, "Height");
      border_h = new NumberBox(this, 1, MapFormat.MAX_BORDER_SIZE);
      backdrop = new Button(this, "Backdrop color...", choose_backdrop);
      trim = new Button(this, "Remove empty chunks", () => session?.trim());
      every_metatile = new CheckBox(this, "Every metatile in the dictionary",
                                    () => session?.set_uses_all(every_metatile!.is_checked));

      tips.add(border, "Fills the space outside the map. The current tile layer is painted, with the same tools as " +
                       "the map; it has no attributes and is always blocked.");
      tips.add(backdrop, "The color behind every layer");
      tips.add(trim, "Remove the chunks without a painted cell");
      tips.add(every_metatile, "On: the map's cells index all metatiles of its tilesets in order, as imported maps " +
                               "do. Off: the dictionary lists the metatiles painted. The map looks the same either " +
                               "way.");

      border_w.changed += _ => session?.resize_border(border_w.number, border_h.number);
      border_h.changed += _ => session?.resize_border(border_w.number, border_h.number);
   }

   /// <summary>Shows a session, or nothing.</summary>
   public void show(MapSession? shown)
   {
      session = shown;
      border.show(session);

      if (session?.map is JsonObject map)
      {
         MapBorder pattern = MapBorder.of(map);
         border_w.number = pattern.w;
         border_h.number = pattern.h;
         every_metatile.is_checked = MapDictionary.uses_all(map);
      }
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      PixelRect space = new PixelRect(0, 0, w, h).grown(-Metrics.SPACING);
      every_metatile.place(Metrics.take_bottom(ref space));
      PixelRect buttons = Metrics.take_bottom(ref space);
      backdrop.place(Metrics.take_left(ref buttons, (buttons.w - Metrics.SPACING) / 2));
      trim.place(buttons);

      PixelRect sizes = Metrics.take_bottom(ref space);
      PixelRect left = Metrics.take_left(ref sizes, (sizes.w - Metrics.SPACING) / 2);
      border_w.place(Metrics.take_label(ref left, w_label, WIDTH_LABEL));
      border_h.place(Metrics.take_label(ref sizes, h_label, HEIGHT_LABEL));
      border.place(space);
   }

   private void choose_backdrop()
   {
      if (session?.map is JsonObject map &&
          Dialogs.ask_color(MapPainter.parse(map.text("backdrop"))) is Rgba color)
      {
         session.set_backdrop($"#{color.r:x2}{color.g:x2}{color.b:x2}");
      }
   }
}
