using System.Text;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Projects;
using Jade.Core.Text;

namespace Jade.Core.Pages.Projects;

/// <summary>The characters of the game's language and their codes.</summary>
/// <param name="page">The Project page.</param>
internal sealed class CodePagePanel(ProjectPage page) : PagePanel
{
   private const int SIDE = 16;
   private const int USES_SHOWN = 3;
   private const int CELL = CellFont.CELL + 1;
   private const int PICTURE = SIDE * CELL + 1;
   private const int GLYPH_ZOOM = 2;
   private const double COLUMN_WIDTH = 34;
   private const double HEADING_WIDTH = 40;
   private const string FREE = "#f4f4f4";
   private const string CONTROL = "#d0d0d8";

   private static readonly (byte r, byte g, byte b) grid_color = (200, 200, 208);
   private static readonly (byte r, byte g, byte b) selected_color = (48, 120, 208);
   private static readonly (byte r, byte g, byte b) ink_color = (24, 24, 32);
   private static readonly (byte r, byte g, byte b) shadow_color = (150, 150, 165);
   private static readonly (byte r, byte g, byte b) paper_color = (255, 255, 255);

   private Document? page_document;
   private Document? opened_for;
   private int code;
   private string? picked;
   private int picked_alias = -1;
   private OrderedDictionary<string, List<string>>? missing;
   private string? missing_problem;
   private object revision = new();

   public override string id => "codepage";

   public override string title => "Code page";

   public override Document? undo_document => page_document;

   /// <summary>The game's code page, or null when it uses the engine's.</summary>
   public Document? document => page_document;

   public override void documents_changed()
   {
      missing = null;
      revision = new object();
      refresh();
   }

   /// <summary>Forgets the open page.</summary>
   public void close()
   {
      page_document = null;
      opened_for = null;
      missing = null;
      picked = null;
      picked_alias = -1;
      revision = new object();
   }

   public override Node view()
   {
      string? problem = open();
      CodePage shown = CodePage.DEFAULT;

      try
      {
         shown = page_document is null ? CodePage.DEFAULT : CodePageEdits.check(page_document.data);
      }
      catch (DocumentError e)
      {
         problem = e.Message;
      }

      string heading = page_document is null || problem is not null
         ? $"{problem}\nShown: the engine's default page (printable ASCII)."
         : $"Language {JsonText.repr(shown.id)}: {Path.GetFileName(page_document.path)}" +
           (page_document.dirty ? " *" : "");
      string? font_problem = page.project is null ? null : CodePageEdits.font_problem(page.project, shown);
      return new Split(true,
         new Column(
            new Row(new Label(heading) { weight = 1 },
                    page.project is not null && page_document is null
                       ? new Button("Give the game its own code page", () => attempt(give_own))
                       {
                          tip = "Copies the engine's default page into data/text/ and names it in the project",
                       }
                       : null),
            grid(shown) with { weight = 1 },
            code_row(shown),
            font_problem is null ? null : new Label(font_problem, TextStyle.Error),
            new Group("Glyphs of the game's fonts", glyph_picture(shown)) { folds = true })
         {
            weight = 3,
         },
         new Column(
            new Label("Characters the game's texts use that the page lacks"),
            missing_list(shown) with { weight = 1 },
            new Row(new Button("Give it the selected code", () => change($"Set {CodePageEdits.key_of(code)}",
                                  document => CodePageEdits.set_code(document, code, picked!)))
                    {
                       tip = "The selected grid code gets the character picked in this list",
                       enabled = page_document is not null && picked is not null,
                    },
                    new Button("Alias...", () => attempt(() => ask_alias(picked!)))
                    {
                       tip = "Fold the character onto text the page maps (e.g. a curly quote onto ')",
                       enabled = page_document is not null && picked is not null,
                    })
            {
               wraps = true,
            },
            new Label("Aliases"),
            alias_table() with { weight = 1 },
            new Row(new Button("Add...", () => attempt(ask_new_alias)) { enabled = page_document is not null },
                    new Button("Remove", remove_alias) { enabled = picked_alias >= 0 }))
         {
            weight = 2,
         });
   }

   // -- the page --------------------------------------------------------------------------------------------------

   /// <summary>Opens the project's page if it is not open yet.</summary>
   /// <returns>Why there is none, or null.</returns>
   private string? open()
   {
      if (page.project is not Document project)
      {
         close();
         return "No project open.";
      }

      if (opened_for == project && page_document is not null)
      {
         return null;
      }

      try
      {
         string path = GameTexts.page_path(project) ?? throw new DocumentError(
            "the game uses the engine's default code page; give it its own first");
         page_document = page.workspace.open(path, CodePage.SCHEMA, page);
         opened_for = project;
         return null;
      }
      catch (Exception e) when (e is DocumentError or ManifestError or IOException or UnauthorizedAccessException or
                                     System.Text.Json.JsonException)
      {
         page_document = null;
         return e.Message;
      }
   }

   private Table grid(CodePage shown)
   {
      List<TableColumn> columns =
      [
         new("") { width = HEADING_WIDTH },
         .. Enumerable.Range(0, SIDE).Select(column => new TableColumn($"{column:X}") { width = COLUMN_WIDTH }),
      ];
      return new Table(columns, Enumerable.Range(0, SIDE).Select(IReadOnlyList<TableCell> (row) =>
      [
         $"{row * SIDE:X2}", .. Enumerable.Range(row * SIDE, SIDE).Select(value => cell_of(shown, value)),
      ]).ToList())
      {
         key = "grid", selected_row = code / SIDE,
         select = (row, column) =>
         {
            if (column > 0)
            {
               code = row * SIDE + column - 1;
               revision = new object();
               refresh();
            }
         },
      };
   }

   private static TableCell cell_of(CodePage shown, int value)
   {
      string name = CodePageEdits.key_of(value);

      if (value > CodePageEdits.LAST_CODE)
      {
         return new TableCell("ctl") { background = CONTROL, tip = $"{name}: a text control code" };
      }

      return shown.characters.TryGetValue(value, out string? character)
         ? new TableCell(character) { tip = $"{name}: {described(character)}" }
         : new TableCell("") { background = FREE, tip = $"{name}: no character" };
   }

   private Row code_row(CodePage shown)
   {
      bool is_control = code > CodePageEdits.LAST_CODE;
      bool can_change = page_document is not null && !is_control;
      string now = shown.characters.GetValueOrDefault(code, "");
      return new Row(
         new Label($"Code {CodePageEdits.key_of(code)}{(is_control ? " (control)" : "")}"),
         new TextField(null, now, text => set_character(now, text)) { enabled = can_change, key = "character" },
         new Button("Unset", () => set_character(now, ""))
         {
            tip = "Leave the code without a character", enabled = can_change && now.Length > 0,
         });
   }

   private Canvas glyph_picture(CodePage shown)
   {
      return new Canvas(PICTURE, PICTURE, revision, () => draw(shown))
      {
         zoom = GLYPH_ZOOM, checkered = false, key = "glyphs",
         pointer = input =>
         {
            if (input is { phase: PointerPhase.Press, x: >= 0 and < PICTURE - 1, y: >= 0 and < PICTURE - 1 })
            {
               code = input.y / CELL * SIDE + input.x / CELL;
               revision = new object();
               refresh();
            }
         },
      };
   }

   private PixelImage draw(CodePage shown)
   {
      PixelImage picture = new(PICTURE, PICTURE);
      Dictionary<int, byte[]> glyphs = [];

      try
      {
         glyphs = CellFont.glyphs(shown, page.project is null ? null : GameTexts.font_files(page.project));
      }
      catch (Exception e) when (e is DocumentError or IOException or UnauthorizedAccessException)
      {
         // The line above the picture says what is wrong with the fonts.
      }

      for (int y = 0; y < PICTURE; y++)
      {
         for (int x = 0; x < PICTURE; x++)
         {
            bool is_line = x % CELL == 0 || y % CELL == 0;
            int value = Math.Min(y / CELL, SIDE - 1) * SIDE + Math.Min(x / CELL, SIDE - 1);
            byte ink = is_line || !glyphs.TryGetValue(value, out byte[]? glyph)
               ? (byte)0
               : glyph[(y % CELL - 1) * CellFont.CELL + x % CELL - 1];
            picture.set(y * PICTURE + x, is_line ? grid_color : ink switch
            {
               CellFont.INK => ink_color,
               CellFont.SHADOW => shadow_color,
               _ => paper_color,
            });
         }
      }

      int left = code % SIDE * CELL;
      int top = code / SIDE * CELL;

      for (int i = 0; i <= CELL; i++)
      {
         foreach ((int x, int y) in new[] { (left + i, top), (left + i, top + CELL), (left, top + i),
                                            (left + CELL, top + i) })
         {
            picture.set(y * PICTURE + x, selected_color);
         }
      }

      return picture;
   }

   private EntryList missing_list(CodePage shown)
   {
      find_missing(shown);
      List<ListEntry> entries = missing_problem is not null
         ? [new ListEntry("", $"({missing_problem})") { selectable = false }]
         : missing!.Select(found => new ListEntry(found.Key, described(found.Key))
         {
            detail = string.Join("; ", found.Value.Take(USES_SHOWN)) +
                     (found.Value.Count > USES_SHOWN ? $" and {found.Value.Count - USES_SHOWN} more" : ""),
            tip = string.Join('\n', found.Value),
         }).ToList();

      if (entries.Count == 0)
      {
         entries.Add(new ListEntry("", "(none: the page has every character the texts use)") { selectable = false });
      }

      return new EntryList(entries, picked, character =>
      {
         picked = character;
         refresh();
      })
      {
         key = "missing",
      };
   }

   private void find_missing(CodePage shown)
   {
      if (missing is not null)
      {
         return;
      }

      missing_problem = null;

      try
      {
         missing = page.project is null ? [] : TextUses.missing(page.project, shown);
      }
      catch (DocumentError e)
      {
         missing = [];
         missing_problem = e.Message;
      }

      picked = picked is not null && missing.ContainsKey(picked) ? picked : null;
   }

   private List<string> aliases => page_document?.data.child("aliases")?.Keys.ToList() ?? [];

   private Table alias_table()
   {
      List<string> texts = aliases;
      picked_alias = picked_alias < texts.Count ? picked_alias : -1;
      return new Table([new("Text"), new("Encodes as")], texts.Select(IReadOnlyList<TableCell> (text) =>
      [
         text, page_document!.data.child("aliases")!.text(text) ?? "",
      ]).ToList())
      {
         key = "aliases", selected_row = picked_alias, select = (row, _) =>
         {
            picked_alias = row;
            refresh();
         },
      };
   }

   /// <summary>A character with its numbers.</summary>
   private static string described(string character)
   {
      return $"{character}  {string.Join(' ', character.EnumerateRunes().Select(c => $"U+{c.Value:X4}"))}";
   }

   // -- changes ---------------------------------------------------------------------------------------------------

   private bool change(string label, Action<Document> action)
   {
      return page_document is Document document && attempt(() => document.edit(label, () => action(document)));
   }

   private void set_character(string now, string text)
   {
      string name = CodePageEdits.key_of(code);

      if (text.Length == 0 && now.Length > 0)
      {
         change($"Unset {name}", document => CodePageEdits.unset_code(document, code));
      }
      else if (text.Normalize(NormalizationForm.FormC) != now)
      {
         change($"Set {name}", document => CodePageEdits.set_code(document, code, text));
      }
   }

   private async Task ask_new_alias()
   {
      if (await host.ask_text("Alias", "Text to fold (e.g. a curly quote):") is { Length: > 0 } text)
      {
         await ask_alias(text);
      }
   }

   private async Task ask_alias(string text)
   {
      if (await host.ask_text("Alias", $"{JsonText.repr(text)} encodes as (mapped characters):")
         is { Length: > 0 } target)
      {
         change("Alias", document => CodePageEdits.set_alias(document, text, target));
      }
   }

   private void remove_alias()
   {
      string text = aliases[picked_alias];
      change("Remove alias", document => CodePageEdits.set_alias(document, text, null));
   }

   private void give_own()
   {
      Document project = page.project!;
      project.edit("Own code page", () => CodePageEdits.give_own(project));
      close();
      open();
   }
}
