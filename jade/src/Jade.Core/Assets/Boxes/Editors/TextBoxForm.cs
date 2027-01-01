using System.Globalization;
using Jade.Core.Assets.Tables;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Boxes.Editors;

/// <content>The settings of the chosen style.</content>
public sealed partial class TextBoxPanel
{
   private static readonly Dictionary<string, string> left_out = new()
   {
      ["char_block"] = "(the layer's)", ["arrow"] = "(none)",
   };

   // What a window can use of a setting's range.
   private static readonly Dictionary<string, int> highest = new()
   {
      ["bg"] = BoxLimits.LAYERS - 1, ["palette_bank"] = BoxLimits.BANKS - 1, ["first_tile"] = BoxLimits.LAST_TILE,
      ["x"] = BoxLimits.MAP_CELLS - 1, ["y"] = BoxLimits.MAP_CELLS - 1, ["width"] = BoxLimits.MAP_CELLS,
      ["height"] = BoxLimits.MAP_CELLS,
   };

   private Column form(JsonObject style)
   {
      List<string> fonts = TextBoxFonts.known(manifest);
      return new Column(
         Choice.of("Font", ["", .. fonts], style.text("font") ?? "",
                   name => change("Font", () => BoxStyles.set_font(manifest, key!, name))),
         control_fonts(style, fonts),
         settings(style, BoxSettings.WINDOW, "Window (window::Config)"),
         settings(style, BoxSettings.FRAME, "Frame (window::Frame)"),
         window_colors(style), frame_lines(style), frame_colors(style), arrow_view(style), checks(style, fonts),
         table_view()) { key = $"form {key}" };
   }

   private bool change(string label, Action edits) => key is not null && edit(label, edits);

   private Group settings(JsonObject style, string group, string title)
   {
      Dictionary<string, string> remarks = BoxSettings.remarks(group);
      List<Node?> fields = BoxSettings.ALL.Where(s => s.group == group)
                                      .Select(s => (Node?)field(style, s, remarks.GetValueOrDefault(s.name))).ToList();
      return new Group(title, rows_of(fields, SETTINGS_PER_ROW));
   }

   private Node field(JsonObject style, BoxSetting setting, string? remark)
   {
      string tip = $"{setting.group}.{setting.name}{(string.IsNullOrEmpty(remark) ? "" : $": {remark}")}";
      object? value = BoxStyle.value(style, setting.group, setting.name);
      void set(object? given)
      {
         if (!JsonValues.same(given, value))
         {
            change($"{setting.group} {setting.name}",
                   () => BoxStyles.set_value(manifest, key!, setting.group, setting.name, given));
         }
      }

      string id = $"{setting.group} {setting.name}";
      return setting.words.Count > 0
         ? Choice.of(setting.name, setting.words, (string)value!, set) with { key = id, tip = tip, weight = 1 }
         : new NumberField(setting.name, value as long?, setting.lowest,
                           Math.Min(setting.highest, highest.GetValueOrDefault(setting.name, setting.highest)),
                           number => set((long)number))
         {
            key = id, tip = $"{tip} ({setting.lowest}-{setting.highest})", weight = 1,
            placeholder = left_out.GetValueOrDefault(setting.name), clear = setting.is_optional ? () => set(null)
               : null,
         };
   }

   private Group control_fonts(JsonObject style, List<string> fonts)
   {
      List<(int number, string font)> table = TextBoxFonts.control_fonts(style).Select(f => (f.Key, f.Value)).ToList();
      string? picked = control_font is not null && fonts.Contains(control_font) ? control_font : fonts.FirstOrDefault();
      void set(int number, string? name)
      {
         change("Font control", () => BoxStyles.set_control_font(manifest, key!, number, name));
      }

      return new Group("Font control fonts (the text's {font:n} draws in font n)", new Column(
         new Table(font_columns, table.Select(f => (IReadOnlyList<TableCell>)[$"{f.number}", f.font]).ToList())
         {
            key = "control fonts", selected_row = control_row, select = (row, _) =>
            {
               control_row = row;
               refresh();
            },
         },
         new Row(
            new NumberField(null, control_number, 0, TextBoxCompiler.MAX_FONTS - 1, number =>
            {
               control_number = (int)number;
               refresh();
            }) { key = "control number" },
            Choice.of(null, fonts, picked ?? "", name =>
            {
               control_font = name;
               refresh();
            }) with { key = "control font", weight = 1 },
            new Button("Set", () => set(control_number, picked)) { key = "set control font",
                                                                  enabled = picked is not null },
            new Button("Remove", () => set(table[control_row].number, null))
            {
               key = "remove control font", enabled = control_row >= 0 && control_row < table.Count,
            })));
   }

   // -- colors ------------------------------------------------------------------------------------------------------

   private Group window_colors(JsonObject style)
   {
      List<string> colors = colors_of(BoxStyle.pens(style));
      bool is_stored = BoxStyle.palette(style) is not null;
      return new Group("Bank colours (palette bank entries; entry 0 is the backdrop)", new Column(
         color_fields(colors, "color", true, (entry, color) =>
         {
            List<string> changed = [.. colors];
            changed[entry] = color;

            if (entry > 0 && is_stored)
            {
               change("Bank colour", () => BoxStyles.set_palette(manifest, key!, changed[1..]));
            }
            else
            {
               change("Preview colour", () => BoxStyles.set_preview_colors(manifest, key!, changed));
            }
         }),
         new Check("Stored in the style (palette: the game loads these colours)", is_stored, on =>
                      change("Palette", () => BoxStyles.set_palette(manifest, key!, on ? colors[1..] : null)))
         {
            key = "stored",
         }));
   }

   private Group frame_colors(JsonObject style)
   {
      List<string> colors = colors_of(BoxStyle.frame_pens(style));
      bool is_own = BoxStyle.frame_palette(style) is not null;
      return new Group("Frame bank colours (frame palette; off: the window's)", new Column(
         color_fields(colors, "frame color", is_own, (entry, color) =>
         {
            List<string> changed = [.. colors];
            changed[entry] = color;

            // Entry 0 is clear in a frame.
            if (entry > 0)
            {
               change("Frame colour", () => BoxStyles.set_frame_palette(manifest, key!, changed[1..]));
            }
         }),
         new Check("Own colours (frame palette)", is_own, on => change(
                      "Frame palette", () => BoxStyles.set_frame_palette(
                         manifest, key!, on ? colors_of(BoxStyle.pens(style))[1..] : null))) { key = "frame own" }));
   }

   private static List<string> colors_of(TextPens pens) => pens.colors.Select(c => c.ToString()).ToList();

   private static Column color_fields(List<string> colors, string name, bool is_enabled, Action<int, string> set)
   {
      return rows_of(colors.Select((color, i) => (Node?)new ColorField($"{i}", color, given =>
      {
         if (given != color)
         {
            set(i, given);
         }
      }) { key = $"{name} {i}", enabled = is_enabled }).ToList(), COLORS_PER_ROW);
   }

   // -- the frame's and the arrow's pictures ------------------------------------------------------------------------

   private Row frame_lines(JsonObject style)
   {
      (int outer, int inner) = BoxStyle.frame_entries(style);
      string? image = BoxStyle.frame_image(style);
      void set(int first, int second)
      {
         if ((first, second) != (outer, inner))
         {
            change("Frame art", () => BoxStyles.set_frame_entries(manifest, key!, [first, second]));
         }
      }

      return new Row(
         new NumberField("Frame art lines (outer, inner)", outer, 0, TextPens.BANK_COLORS - 1, n => set((int)n, inner))
         {
            key = "outer",
         },
         new NumberField(null, inner, 0, TextPens.BANK_COLORS - 1, n => set(outer, (int)n)) { key = "inner" },
         new TextField("Frame image", image ?? "", given =>
         {
            string? path = given.Trim() is { Length: > 0 } text ? text : null;

            if (path != image)
            {
               change("Frame image", () => BoxStyles.set_frame_image(manifest, key!, path));
            }
         })
         {
            weight = 1,
            placeholder = BoxStyle.preview_image(style) is string old ? $"(preview picture {old})"
               : "generated from the two entries",
            tip = "frame.image: a 24x24 palette PNG of the nine frame parts in reading order, relative to the manifest " +
                  "(the game loads it into the frame's tiles)",
         }) { wraps = true };
   }

   private Group arrow_view(JsonObject style)
   {
      JsonObject? arrow = BoxStyle.arrow_image(style);
      PixelImage? strip = BoxPicture.arrow_strip(style, manifest.folder);
      const int MOST = TextBoxCompiler.MAX_ARROW_ROWS;
      return new Group(
         "Arrow image (window arrow_image: the prompt arrow steps through an image's rows)", new Column(
            new Row(
               new TextField("Image", PythonValues.text_of(arrow?.get("image") ?? ""), path =>
                             set_arrow(arrow, "image", path.Trim()))
               {
                  key = "arrow image", weight = 1, placeholder = "(none: the arrow glyph blinks)",
                  tip = "An 8-pixel-wide palette PNG relative to the manifest; its indices are the bank's entries, 0 shows " +
                        "the window's background",
               },
               new Button("None", () => set_arrow(arrow, "image", "")) { tip = "No arrow image (the glyph blinks)" }),
            new Row(
               new NumberField("Height", arrow?.get("height") as long?, 0, MOST, number =>
                               set_arrow(arrow, "height", (long)number))
               {
                  key = "arrow height", placeholder = "(the image's)", clear = () => set_arrow(arrow, "height", 0L),
                  enabled = arrow is not null,
               },
               new NumberField("Delay", arrow?.integer("delay", 0) ?? 0, 0, MOST, number =>
                               set_arrow(arrow, "delay", (long)number))
               {
                  key = "arrow delay", tip = "Frames between two steps (the first step shows at once)",
                  enabled = arrow is not null,
               }),
            new TextField("Steps", string.Join(", ", (arrow?.array("steps") ?? []).Select(PythonValues.text_of)),
                          text => set_steps(arrow, text))
            {
               key = "arrow steps", placeholder = "0", enabled = arrow is not null,
               tip = "The image row each step shows first, comma-separated (e.g. 0, 1, 2, 1)",
            },
            strip is null ? null : show(strip, STRIP_ZOOM, (manifest.revision, key), "arrow strip")));
   }

   private void set_steps(JsonObject? arrow, string text)
   {
      List<object?> steps = [];

      foreach (string word in text.Split([',', ' '], StringSplitOptions.RemoveEmptyEntries))
      {
         if (!long.TryParse(word, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out long step))
         {
            refresh();
            say("arrow steps are numbers (image rows), e.g. 0, 1, 2, 1");
            return;
         }

         steps.Add(step);
      }

      set_arrow(arrow, "steps", new JsonArray(steps.Count > 0 ? steps : [0L]));
   }

   /// <summary>Changes a setting of the arrow's picture; an empty path takes the picture out.</summary>
   private void set_arrow(JsonObject? arrow, string name, object value)
   {
      JsonObject? changed = null;

      if (name != "image" || value is not "")
      {
         JsonObject given = arrow is null ? [] : JsonValues.copy_object(arrow);
         given[name] = value;
         changed = new JsonObject
         {
            ["image"] = given.get("image"), ["steps"] = given.get("steps") ?? new JsonArray([0L]),
            ["delay"] = given.get("delay") ?? 0L,
         };

         // Without a height the picture is shown whole.
         if (given.get("height") is long and not 0)
         {
            changed["height"] = given["height"];
         }
      }

      if (!JsonValues.same(changed, arrow))
      {
         change("Arrow image", () => BoxStyles.set_arrow(manifest, key!, changed));
      }
   }

   // -- checks and tables -------------------------------------------------------------------------------------------

   private Label checks(JsonObject style, List<string> fonts)
   {
      List<string> problems = BoxChecks.check(style, manifest.folder, font, fonts);
      WindowStorage storage = new(BoxStyle.window(style, "width"), BoxStyle.window(style, "height"));
      string text = problems.Count > 0 ? string.Join('\n', problems) : "The engine draws this box as shown.";
      return new Label($"{text}\nWindow storage: {storage}", style_of(problems.Any(p => p.StartsWith(BoxChecks.ERROR))))
      {
         key = "checks",
      };
   }

   private Row table_view()
   {
      List<TableRef> tables = found_texts.tables;
      return new Row(
         new Choice("Table", tables.Select(name_of).ToList(), tables.FindIndex(t => t.path == table_path), i =>
         {
            table_path = tables[i].path;
            show_again();
         }) { weight = 1 },
         new Button("Apply to table", apply_to_table)
         {
            tip = "The table's box gets this style's width (less the left margin) and lines",
         });
   }

   private static Column rows_of(List<Node?> nodes, int across)
   {
      return new Column(nodes.Chunk(across).Select(row => (Node?)new Row(row)).ToArray());
   }
}
