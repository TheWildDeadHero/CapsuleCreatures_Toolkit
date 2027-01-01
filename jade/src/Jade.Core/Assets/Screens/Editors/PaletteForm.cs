using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Panels;
using Jade.Core.Text;

namespace Jade.Core.Assets.Screens.Editors;

/// <summary>The colors of a palette, a bank per row.</summary>
/// <param name="edit">Changes the asset.</param>
/// <param name="refresh">Shows the panel again.</param>
/// <param name="say">Shows a line in the status bar.</param>
internal sealed class PaletteForm(GraphicsEdit edit, Action refresh, Action<string> say)
{
   private const int SIZE = ScreenColors.BANK_SIZE;
   private const string CHOSEN_MARK = "\u25cf";
   private const string BLACK = "#000000";

   private static readonly TableColumn[] columns =
      [new("Bank"), .. Enumerable.Range(0, SIZE).Select(i => new TableColumn($"{i}"))];

   private int chosen;

   /// <summary>The form.</summary>
   public Node view(CompiledPalette? palette)
   {
      IReadOnlyList<int> colors = palette?.colors ?? [];
      int banks = Math.Max(1, (colors.Count + SIZE - 1) / SIZE);
      string shown = chosen < colors.Count ? ScreenColors.hex_of(colors[chosen]) : "";
      return new Column(
         new NumberField("Banks", banks, 1, ScreenColors.MAX_COLORS / SIZE,
                         n => edit("Palette banks", (manifest, key) =>
                                   ScreenGraphics.set_banks(manifest, key, (int)n))),
         new Table(columns, Enumerable.Range(0, banks).Select(b => row_of(colors, b)).ToList())
         {
            key = "colors", selected_row = chosen / SIZE, select = (row, column) =>
               choose(row * SIZE + Math.Max(0, column - 1)),
         },
         new Row(
            new TextField($"Colour of entry {chosen}", shown, typed) { key = "color", placeholder = "#rrggbb",
                                                                      weight = 1 },
            new ColorField(null, shown.Length > 0 ? shown : BLACK, given => set(given))
            {
               key = "pick", tip = "Choose the colour (5 bits a channel are kept)",
            }),
         new Label("Entry 0 of a bank is transparent for tiles and sprites; a BG bank 0's entry 0 is the backdrop.",
                   TextStyle.Muted));
   }

   /// <summary>Chooses a color.</summary>
   public void choose(int color)
   {
      chosen = Math.Clamp(color, 0, ScreenColors.MAX_COLORS - 1);
      refresh();
   }

   private IReadOnlyList<TableCell> row_of(IReadOnlyList<int> colors, int bank)
   {
      return
      [
         $"bank {bank}",
         .. Enumerable.Range(bank * SIZE, SIZE).Select(i => new TableCell(i == chosen ? CHOSEN_MARK : "")
         {
            background = i >= colors.Count ? null : hex(Color5.from_bgr555(colors[i]).expanded()),
            tip = $"entry {i}: {(i < colors.Count ? ScreenColors.hex_of(colors[i]) : "not given")}",
         }),
      ];
   }

   private static string hex((byte r, byte g, byte b) color) => $"#{color.r:x2}{color.g:x2}{color.b:x2}";

   private void typed(string text)
   {
      text = text.Trim();

      if (text.StartsWith('#'))
      {
         set(text);
      }
      else if (PythonText.parse_integer(text) is { } number && number >= long.MinValue && number <= long.MaxValue)
      {
         set((long)number);
      }
      else
      {
         refresh();
         say($"{Json.JsonText.repr(text)}: a colour is #rrggbb or a BGR555 number");
      }
   }

   private void set(object color)
   {
      edit("Set colour", (manifest, key) => ScreenGraphics.set_color(manifest, key, chosen, color));
   }
}
