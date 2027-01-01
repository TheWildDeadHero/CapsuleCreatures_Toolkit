using Jade.Core.Assets.Fonts;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Jade.Core.Text;

namespace Jade.Core.Assets.Editors;

/// <summary>Proportional fonts: glyphs painted by hand, their widths, and the font's metrics.</summary>
public sealed class FontPanel(AssetsPage page) : AssetPanel(page)
{
   private const int EDIT_ZOOM = 16;
   private const int ICON_ZOOM = 2;
   private const int PREVIEW_ZOOM = 3;
   private const int PREVIEW_MARGIN = 2;
   private const int MISSING_SHOWN = 80;
   private const int GRID_WEIGHT = 3;
   private const int SETTINGS_WEIGHT = 2;
   private const int DARKER = 115;
   private const int PERCENT = 100;

   private static readonly string[] pixel_names = ["transparent", "ink", "shadow", "fill"];

   private static readonly (byte r, byte g, byte b)[] pixel_colors =
      [(232, 232, 236), (40, 40, 48), (150, 150, 160), (255, 255, 255)];

   private static readonly (byte, byte, byte) grid_line = (176, 176, 184);
   private static readonly (byte, byte, byte) width_line = (208, 64, 64);
   private static readonly (byte, byte, byte) height_line = (48, 112, 208);

   private string? path;
   private string? key;
   private int value = 1;
   private string sample = "The quick brown fox jumps over the lazy dog.";
   private List<string>? stroke;

   /// <inheritdoc/>
   public override string id => "fonts";

   /// <inheritdoc/>
   public override string title => "Fonts";

   /// <inheritdoc/>
   public override Document? undo_document => page.session is null || path is null ? null : opened();

   private CodePage code_page => session.text.page;

   /// <inheritdoc/>
   protected override Node content()
   {
      List<(string label, string path)> fonts = session.fonts();
      path = path is not null && fonts.Any(f => f.path == path) ? path : fonts.FirstOrDefault().path;
      Document? font = opened();
      Choice choice = new("Font", fonts.Select(f => $"{f.label} ({Path.GetFileName(f.path)})").ToList(),
                          fonts.FindIndex(f => f.path == path), i =>
      {
         (path, key) = (fonts[i].path, null);
         refresh();
      });

      if (font is null)
      {
         return new Column(choice,
                           new Label("This manifest names no proportional font (a font asset or a table's font).")
         {
            key = "verdict",
         });
      }

      List<GlyphRow> glyphs = FontEdits.glyph_rows(font, code_page);
      key = glyphs.Any(g => g.key == key) ? key : glyphs.FirstOrDefault()?.key;
      return new Split(true, glyph_list(font, choice, glyphs), glyph_editor(font), settings(font, glyphs.Count));
   }

   private Document? opened()
   {
      try
      {
         return path is null ? null : session.font_file(path);
      }
      catch (DocumentError e)
      {
         say(e.Message);
         return null;
      }
   }

   // -- the view ----------------------------------------------------------------------------------------------------

   private Column glyph_list(Document font, Choice choice, List<GlyphRow> glyphs)
   {
      int drawn = FontEdits.drawn_rows(font);
      List<ListEntry> entries = glyphs.Select(glyph =>
      {
         string code = glyph.code is int number ? $"{number:X2}" : "--";
         return new ListEntry(glyph.key, $"{glyph.key} {code}")
         {
            picture = picture_of(glyph.rows, glyph.width, ICON_ZOOM, drawn, false),
            tip = $"{JsonText.repr(glyph.key)}: code {code}, width {glyph.width}",
         };
      }).ToList();
      return new Column(choice,
                        new EntryList(entries, key, select) { key = "glyphs", weight = 1 }) { weight = GRID_WEIGHT };
   }

   private Column glyph_editor(Document font)
   {
      GlyphRow? glyph = key is null ? null : FontEdits.row_of(font, key, code_page);
      string code = glyph?.code is int number ? $", code 0x{number:X2}" : ", no code in the page";
      return new Column(
         new Label(glyph is null ? "" : $"Glyph {JsonText.repr(glyph.key)}{code}") { key = "glyph" },
         new Row(pixel_names.Select((name, i) => (Node?)new Toggle($"{i} {name}", value == i, _ =>
         {
            value = i;
            refresh();
         })).ToList()) { wraps = true },
         glyph is { rows.Count: > 0 } ? new Scroll(canvas(font, glyph)) { weight = 1 } : null,
         new Row(
            new NumberField("Width", glyph?.width ?? 0, 0, FontCompiler.MAX_METRIC,
                            n => edit_glyph("Glyph width", name => FontEdits.set_width(font, name, (int)n)))
            {
               enabled = glyph is not null,
            },
            new Button("Add glyph...", () => attempt(add_glyph)), new Button("Remove glyph", remove_glyph)
            {
               enabled = glyph is not null,
            }) { wraps = true }) { weight = GRID_WEIGHT };
   }

   private Canvas canvas(Document font, GlyphRow glyph)
   {
      IReadOnlyList<string> rows = stroke ?? glyph.rows;
      int drawn = FontEdits.drawn_rows(font);
      return new Canvas(rows[0].Length * EDIT_ZOOM + 1, rows.Count * EDIT_ZOOM + 1,
                        (string.Join(' ', rows), glyph.width, drawn),
                        () => picture_of(rows, glyph.width, EDIT_ZOOM, drawn, true))
      {
         key = "canvas", pointer = input => paint(font, glyph, input),
      };
   }

   private Column settings(Document font, int glyphs)
   {
      (int w, int h) = FontEdits.cell(font);
      string? problem = FontEdits.problem(font, code_page);
      string missing = string.Concat(FontEdits.missing_characters(font, code_page));
      NumberField metric(string label, string name, int missing_value, int highest)
      {
         return new NumberField(label, font.data.integer(name, missing_value), 0, highest, n => edit_font(
                                   label, () => FontEdits.set_metric(font, name, (int)n)));
      }

      return new Column(
         new NumberField("Cell width", w, FontCompiler.CELL_WIDTH_STEP, FontCompiler.MAX_CELL,
                         n => edit_font("Cell", () => FontEdits.set_cell(font, (int)n, h)))
         {
            step = FontCompiler.CELL_WIDTH_STEP,
         },
         new NumberField("Cell height", h, 1, FontCompiler.MAX_CELL,
                         n => edit_font("Cell", () => FontEdits.set_cell(font, w, (int)n))),
         metric("Line height", "line_height", h, FontCompiler.MAX_METRIC),
         metric("Letter spacing", "letter_spacing", 0, FontCompiler.MAX_METRIC),
         metric("Glyph height", FontEdits.GLYPH_HEIGHT, 0, h) with
         {
            placeholder = "whole cell",
            tip = "The rows of each glyph a text window draws (the handheld games' glyph height); rows below it stay " +
                  "in the font but never show (0: the whole cell)",
         },
         new Label(problem is not null ? $"Does not compile: {problem}"
                      : $"Compiles for the code page {JsonText.repr(code_page.id)}: {glyphs} glyphs.",
                   style_of(problem is not null)) { key = "verdict" },
         new Label("Page characters without a glyph: " +
                   (missing.Length > MISSING_SHOWN ? missing[..MISSING_SHOWN] : missing.Length > 0 ? missing : "none"))
         {
            key = "missing",
         },
         new Label("Preview"),
         new TextField(null, sample, text =>
         {
            sample = text;
            refresh();
         }) { key = "sample", live = true },
         preview(font)) { weight = SETTINGS_WEIGHT };
   }

   private Node preview(Document font)
   {
      try
      {
         CompiledFont compiled = FontEdits.compile(font, code_page);
         List<int> codes = code_page.encode(sample, "preview", new TextRules { markup = false });
         return show(TextPicture.render(compiled, codes, TextPens.preview(), PREVIEW_MARGIN), PREVIEW_ZOOM,
                     (sample, font.revision, path), "preview");
      }
      catch (Exception e) when (e is DocumentError or ManifestError)
      {
         return new Label(e.Message, TextStyle.Error) { key = "preview" };
      }
   }

   /// <summary>A glyph's pixels enlarged; what is past its width or height is darker.</summary>
   private static PixelImage picture_of(IReadOnlyList<string> rows, int width, int zoom, int drawn, bool has_lines)
   {
      int w = rows.Count > 0 ? rows[0].Length : 0;
      int extra = has_lines ? 1 : 0;
      PixelImage picture = new(Math.Max(1, w) * zoom + extra, Math.Max(1, rows.Count) * zoom + extra);

      for (int i = 0; i < picture.count; i++)
      {
         (int x, int y) = (i % picture.w, i / picture.w);
         (int column, int row) = (x / zoom, y / zoom);

         if (has_lines && line_at(x, y) is (byte, byte, byte) line)
         {
            picture.set(i, line);
         }
         else
         {
            int digit = row < rows.Count && column < rows[row].Length ? rows[row][column] - '0' : 0;
            (byte r, byte g, byte b) = pixel_colors[digit >= 0 && digit < pixel_colors.Length ? digit : 0];
            picture.set(i, column >= width || row >= drawn ? (darker(r), darker(g), darker(b)) : (r, g, b));
         }
      }

      return picture;

      static byte darker(byte channel) => (byte)(channel * PERCENT / DARKER);

      (byte, byte, byte)? line_at(int x, int y)
      {
         return x == width * zoom || x == width * zoom - 1 ? width_line
            : drawn < rows.Count && (y == drawn * zoom || y == drawn * zoom - 1) ? height_line
            : x % zoom == 0 || y % zoom == 0 ? grid_line : null;
      }
   }

   // -- edits -------------------------------------------------------------------------------------------------------

   private void select(string name)
   {
      (key, stroke) = (name, null);
      refresh();
   }

   private bool edit_font(string label, Action change)
   {
      return opened() is Document font && attempt(() => font.edit(label, change));
   }

   private void edit_glyph(string label, Action<string> change)
   {
      if (key is string name)
      {
         edit_font(label, () => change(name));
      }
   }

   /// <summary>Paints with the pointer; the stroke becomes one edit when the button is let go.</summary>
   private void paint(Document font, GlyphRow glyph, PointerInput input)
   {
      if (input.phase == PointerPhase.Release && stroke is List<string> done)
      {
         stroke = null;

         if (!done.SequenceEqual(glyph.rows))
         {
            edit_font("Paint glyph", () => FontEdits.set_rows(font, glyph.key, done));
         }

         refresh();
         return;
      }

      if (input.phase == PointerPhase.Press)
      {
         stroke = glyph.rows.ToList();
      }

      if (stroke is null || !input.is_down)
      {
         return;
      }

      (int x, int y) = (input.x / EDIT_ZOOM, input.y / EDIT_ZOOM);

      if (input is { x: >= 0, y: >= 0 } && y < stroke.Count && x < stroke[y].Length)
      {
         stroke[y] = FontEdits.with_pixel(stroke[y], x, value);
         refresh();
      }
   }

   private async Task add_glyph()
   {
      if (opened() is Document font &&
          await host.ask_text("New glyph", "Character (or a named glyph's key):") is { Length: > 0 } name &&
          edit_font("Add glyph", () => FontEdits.add_glyph(font, name)))
      {
         key = name;
      }
   }

   private void remove_glyph()
   {
      if (opened() is Document font)
      {
         edit_glyph("Remove glyph", name => FontEdits.remove_glyph(font, name));
      }
   }
}
