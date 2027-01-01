using Jade.Core.Assets.Menus;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Boxes;

/// <summary>Says what is wrong with a text box style.</summary>
public static class BoxChecks
{
   /// <summary>What a problem that stops a build starts with.</summary>
   public const string ERROR = "error";

   /// <summary>Checks a style.</summary>
   /// <param name="style">The style.</param>
   /// <param name="folder">The manifest's folder.</param>
   /// <param name="font">Its font, or null when it is not known.</param>
   /// <param name="fonts">The manifest's fonts, or null to leave the names unchecked.</param>
   /// <returns>Problems that begin with "error:" or "warning:".</returns>
   public static List<string> check(JsonObject style, string folder, CompiledFont? font = null,
                                    IReadOnlyCollection<string>? fonts = null)
   {
      List<string> found = [];

      try
      {
         TextBoxFonts.compile(style, folder);
      }
      catch (DocumentError e)
      {
         found.Add($"error: {e.Message}");
      }

      if (fonts is not null)
      {
         check_fonts(style, fonts, found);
      }

      check_numbers(style, found);
      check_place(style, found);

      if (font is not null)
      {
         check_text(style, font, folder, found);
      }

      found.AddRange(MenuStyles.check(style, font));
      return found;
   }

   private static void check_fonts(JsonObject style, IReadOnlyCollection<string> fonts, List<string> found)
   {
      object? named = style.get("font");

      if (!Compilers.PythonValues.is_true(named))
      {
         found.Add("error: the style names no font (\"font\": a font asset of the manifest)");
      }
      else if (named is not string font || !fonts.Contains(font))
      {
         found.Add($"error: font {JsonText.repr(named)} is no font asset of this manifest");
      }

      found.AddRange(TextBoxFonts.control_fonts(style).Where(f => !fonts.Contains(f.Value)).Select(
         f => $"error: Font control {f.Key}: {JsonText.repr(f.Value)} is no font asset of this manifest"));
   }

   private static void check_numbers(JsonObject style, List<string> found)
   {
      int window(string name) => BoxStyle.window(style, name);
      void refuse(bool is_wrong, string message) => found.AddRange(is_wrong ? [$"error: {message}"] : []);
      long cells = (long)window("width") * window("height");
      long last_tile = window("first_tile") + Math.Max(cells, 1) - 1;
      int frame_bank = BoxStyle.frame(style, "palette_bank");
      refuse(cells > BoxLimits.MAX_TILES,
             $"the window covers {cells} cells; a window has {BoxLimits.MAX_TILES} tiles " +
                                          "(window::kMaxTiles)");
      refuse(cells == 0, "the window has no cells");
      refuse(window("bg") >= BoxLimits.LAYERS, $"layer {window("bg")}: there are {BoxLimits.LAYERS}");
      refuse(window("palette_bank") >= BoxLimits.BANKS,
             $"palette bank {window("palette_bank")}: a map cell names 0-{BoxLimits.BANKS - 1}");
      refuse(frame_bank >= BoxLimits.BANKS, $"frame palette bank {frame_bank}: 0-{BoxLimits.BANKS - 1}");
      refuse(last_tile > BoxLimits.LAST_TILE,
             $"the window's tiles end at {last_tile}; a map cell names tiles 0-{BoxLimits.LAST_TILE}");
      refuse(BoxStyle.frame(style, "first_tile") + BoxLimits.FRAME_PARTS - 1 > BoxLimits.LAST_TILE,
             $"the frame's tiles end past {BoxLimits.LAST_TILE}");
   }

   private static void check_place(JsonObject style, List<string> found)
   {
      int right = BoxStyle.window(style, "x") + BoxStyle.window(style, "width");
      int bottom = BoxStyle.window(style, "y") + BoxStyle.window(style, "height");
      List<(int x, int y, int part)> frame =
         style.get(BoxSettings.FRAME) is null ? [] : BoxPicture.frame_cells(style);

      if (right > BoxLimits.MAP_CELLS || bottom > BoxLimits.MAP_CELLS)
      {
         found.Add($"error: the window leaves the layer's {BoxLimits.MAP_CELLS}x{BoxLimits.MAP_CELLS} map");
      }

      if (right > BoxLimits.SCREEN_COLUMNS || bottom > BoxLimits.SCREEN_ROWS ||
          frame.Any(c => c.x >= BoxLimits.SCREEN_COLUMNS || c.y >= BoxLimits.SCREEN_ROWS))
      {
         found.Add($"warning: the box reaches past the {BoxLimits.SCREEN_COLUMNS}x{BoxLimits.SCREEN_ROWS}-cell screen");
      }

      if (frame.Any(c => c.x >= BoxLimits.MAP_CELLS || c.y >= BoxLimits.MAP_CELLS))
      {
         found.Add("error: the frame leaves the layer's map");
      }
   }

   private static void check_text(JsonObject style, CompiledFont font, string folder, List<string> found)
   {
      int lines = BoxStyle.window(style, "lines");
      int top = BoxStyle.window(style, "top");
      int height = BoxStyle.window(style, "height") * BoxLimits.TILE;
      int last_line = top + Math.Max(lines - 1, 0) * font.line_height;
      int lowest = last_line + drawn_rows(font);

      if (lowest > height)
      {
         found.Add($"warning: {lines} lines of {font.line_height} pixels from {top} reach pixel row {lowest}; the " +
                   $"window is {height} high (the last line is cut)");
      }

      if (BoxStyle.window(style, "left") >= BoxStyle.window(style, "width") * BoxLimits.TILE)
      {
         found.Add("error: the text starts past the window's right edge");
      }

      if (BoxStyle.compiled_arrow(style, folder) is CompiledArrow arrow && last_line + arrow.height > height)
      {
         found.Add($"warning: the arrow image ({arrow.height} rows) at the last line reaches past the window's " +
                   $"{height} pixel rows (cut)");
      }
   }

   /// <summary>Rows down to the lowest one any glyph draws in.</summary>
   private static int drawn_rows(CompiledFont font)
   {
      int lowest = 0;

      foreach (byte[] glyph in font.glyphs)
      {
         int row_bytes = glyph.Length / font.cell_h;
         lowest = Math.Max(lowest, (Array.FindLastIndex(glyph, b => b != 0) + row_bytes) / row_bytes);
      }

      return Math.Min(font.glyphs.Count == 0 ? 0 : lowest, TextPicture.glyph_rows(font));
   }
}
