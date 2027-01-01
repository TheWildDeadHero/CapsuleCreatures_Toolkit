using Jade.Core.Assets;
using Jade.Core.Assets.Fonts;
using Jade.Core.Assets.Images;
using Jade.Core.Assets.Sprites;
using Jade.Core.Assets.Tables;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Cli.Probes.EditRun;

namespace Jade.Cli.Probes;

/// <summary>Probes of what the Assets page edits: assets, sprites, grids, tables, fonts and texts.</summary>
internal static class AssetEditProbes
{
   private const int A = 0;
   private const int B = 1;
   private const int C = 2;
   private const int D = 3;
   private const int E = 4;
   private const int F = 5;

   private static readonly Dictionary<string, EditOperation> assets = new()
   {
      ["add"] = (d, a) => nothing(() => d.add_asset((JsonObject)a[A]!, integer(a[B]))),
      ["remove"] = (d, a) => nothing(() => d.remove_asset(text(a, A))),
      ["rename"] = (d, a) => nothing(() => d.rename_asset(text(a, A), text(a, B))),
      ["reports"] = (d, _) => reports(d),
      ["new_sprite"] = (d, a) => nothing(() => SpriteEdits.create(d, text(a, A), number(a, B), number(a, C),
                                                                  integer(a[D]))),
      ["add_images"] = (d, a) => numbers(SpriteEdits.add_images(d, text(a, A), pictures(d, a[B]), number(a, C),
                                                                integer(a[D]), number(a, E),
                                                                (a[F] as JsonArray)?.OfType<string>().ToList())),
      ["replace_image"] = (d, a) => nothing(() => SpriteEdits.replace_image(d, text(a, A), number(a, B),
                                                                            picture(d, text(a, C)), a[D] as string)),
      ["durations"] = (d, a) => nothing(() => SpriteEdits.set_durations(d, text(a, A), integers(a[B]), number(a, C),
                                                                        number(a, D))),
      ["flips"] = (d, a) => nothing(() => SpriteEdits.set_flips(d, text(a, A), integers(a[B]), number(a, C),
                                                                number(a, D))),
      ["duplicate"] = (d, a) => numbers(SpriteEdits.duplicate_steps(d, text(a, A), integers(a[B]), number(a, C))),
      ["remove_steps"] = (d, a) => nothing(() => SpriteEdits.remove_steps(d, text(a, A), integers(a[B]), number(a, C))),
      ["move_steps"] = (d, a) => numbers(SpriteEdits.move_steps(d, text(a, A), integers(a[B]), number(a, C),
                                                                number(a, D))),
      ["loop"] = (d, a) => nothing(() => SpriteEdits.set_loop(d, text(a, A), a[B] is true, number(a, C))),
      ["add_animation"] = (d, a) => (long)SpriteEdits.add_animation(d, text(a, A), integer(a[B])),
      ["remove_animation"] = (d, a) => nothing(() => SpriteEdits.remove_animation(d, text(a, A), number(a, B))),
      ["stream"] = (d, a) => nothing(() => SpriteEdits.set_stream(d, text(a, A), a[B] is true)),
      ["step_table"] = (d, a) => nothing(() => SpriteEdits.set_step_table(d, text(a, A),
                                                                          a[B] is null ? null : integers(a[B]))),
      ["sheet"] = (d, a) => numbers(SpriteEdits.add_sheet_frames(d, text(a, A), Path.Combine(d.folder, text(a, B)),
                                                                 number(a, C), number(a, D))),
      ["resize"] = (d, a) => nothing(() => SpriteEdits.resize(d, text(a, A), number(a, B), number(a, C))),
      ["look"] = (d, a) => look(d, text(a, A), number(a, B)),
      ["grid_new"] = (d, a) => nothing(() => GridEdits.create(d, text(a, A), number(a, B), number(a, C),
                                                              ((JsonArray)a[D]!).OfType<string>().ToList(),
                                                                 a[E] is true)),
      ["grid_mirror"] = (d, a) => (long)GridEdits.set_right_mirrors_left(d, text(a, A), a[B] is true),
      ["grid_rename"] = (d, a) => nothing(() => GridEdits.rename_row(d, text(a, A), text(a, B), text(a, C))),
      ["grid_add"] = (d, a) => nothing(() => GridEdits.add_row(d, text(a, A), text(a, B), a[C] as string)),
      ["grid_remove"] = (d, a) => nothing(() => GridEdits.remove_row(d, text(a, A), text(a, B))),
      ["grid_move"] = (d, a) => nothing(() => GridEdits.move_row(d, text(a, A), text(a, B), number(a, C))),
      ["grid_add_animation"] = (d, a) => (long)GridEdits.add_animation(d, text(a, A), (JsonObject)a[B]!),
      ["grid_set_animation"] = (d, a) => nothing(() => GridEdits.set_animation(
         d, text(a, A), number(a, B), ((JsonObject)a[C]!).Select(e => (e.Key, e.Value)).ToList())),
      ["grid_remove_animation"] = (d, a) => nothing(() => GridEdits.remove_animation(d, text(a, A), number(a, B))),
      ["grid_look"] = (d, a) => grid_look(d, text(a, A)),
      ["entry_add"] = (d, a) => AssetTables.add_entry(d, text(a, A), text(a, B)),
      ["entry_remove"] = (d, a) => nothing(() => AssetTables.remove_entry(d, text(a, A), text(a, B))),
      ["entry_move"] = (d, a) => nothing(() => AssetTables.move_entry(d, text(a, A), text(a, B), number(a, C))),
      ["language"] = (d, a) => nothing(() => AssetTables.set_language(d, text(a, A), a[B] as string)),
      ["tables"] = (d, _) => tables(d),
      ["set_text"] = (d, a) => nothing(() => TextChecks.set_text(d, text(a, A), text(a, B))),
      ["credits"] = (d, a) => nothing(() => CreditsText.set_pages(d, credits(a[A]), text(a, B))),
      ["credits_read"] = (d, a) => credits_list(CreditsText.pages_of(d, text(a, A))),
   };

   private static readonly Dictionary<string, EditOperation> fonts = new()
   {
      ["width"] = (d, a) => nothing(() => FontEdits.set_width(d, text(a, A), number(a, B))),
      ["pixel"] = (d, a) => nothing(() => FontEdits.set_pixel(d, text(a, A), number(a, B), number(a, C), number(a, D))),
      ["rows"] = (d, a) => nothing(() =>
                                   FontEdits.set_rows(d, text(a, A), ((JsonArray)a[B]!).OfType<string>().ToList())),
      ["add"] = (d, a) => nothing(() => FontEdits.add_glyph(d, text(a, A), integer(a[B]))),
      ["remove"] = (d, a) => nothing(() => FontEdits.remove_glyph(d, text(a, A))),
      ["metric"] = (d, a) => nothing(() => FontEdits.set_metric(d, text(a, A), number(a, B))),
      ["cell"] = (d, a) => nothing(() => FontEdits.set_cell(d, number(a, A), number(a, B))),
      ["look"] = (d, _) => new JsonArray([
         new JsonArray(FontEdits.glyph_rows(d, CodePage.DEFAULT).Select(g => new JsonArray(
            [g.key, (long?)g.code, (long)g.width, new JsonArray(g.rows)]))),
         new JsonArray(FontEdits.missing_characters(d, CodePage.DEFAULT)), (long)FontEdits.drawn_rows(d),
         FontEdits.problem(d, CodePage.DEFAULT)]),
      ["draw"] = (d, a) => digest(TextPicture.render(
         FontEdits.compile(d, CodePage.DEFAULT), integers(a[A]), TextPens.preview(), number(a, B),
         new Dictionary<int, IReadOnlyList<int>> { [1] = [0x41, 0x42] })),
   };

   /// <summary>Adds the probes to a table.</summary>
   public static void add(ProbeTable table)
   {
      table.add("assets.edits", request => run(request, assets));
      table.add("fonts.edits", request => run(request, fonts));
      table.add("images.fit", request => digest(ImageFit.prepare(
         PngFile.read(request.text("path")!), number(request.array("size")!, A), number(request.array("size")!, B),
         Enum.Parse<FitMode>(request.text("mode")!, true),
         Enum.Parse<TransparencyMode>(request.text("transparency")!, true), Color5.parse_rgb(request.get("color")))));
      table.add("texts.preview", request =>
      {
         string text = request.text("text")!;
         PageFont? font = request.text("page") is null ? null : page_font(AssetProbes.page_of(request));
         return new JsonArray([
            digest(ScreenPicture.credits_page(text, request.text("more")!, font)),
            digest(ScreenPicture.text_box(text, font)),
               digest(ScreenPicture.text_layer(text, 1, 1, LineAlign.Left, font)),
            digest(ScreenPicture.text_layer(text, 15, 8, LineAlign.Center, font)),
            digest(ScreenPicture.text_layer(text, 28, 2, LineAlign.Right, font)),
            new JsonArray(TextChecks.check(text, number(request.array("fits")!, A), number(request.array("fits")!, B),
                                           font?.page)),
            credits_list(CreditsText.parse(text)), CreditsText.format(CreditsText.parse(text))]);
      });
      table.add("texts.context", request =>
      {
         string path = request.text("path")!;
         GameText context = GameText.for_manifest(path);
         return new JsonObject
         {
            ["page"] = context.page.id, ["scripts"] = context.scripts,
            ["placeholders"] = new JsonObject().with(context.placeholder_codes().OrderBy(p => p.Key)
                                                            .Select(p => ($"{p.Key}", (object?)numbers(p.Value)))),
         };
      });
   }

   private static PageFont page_font(CodePage page) => new(page, CellFont.glyphs(page));

   private static int number(JsonArray values, int at) => (int)(long)values[at]!;

   private static PixelImage picture(Document manifest, string path)
   {
      return PngFile.read(Path.Combine(manifest.folder, path));
   }

   private static List<PixelImage> pictures(Document manifest, object? paths)
   {
      return ((JsonArray)paths!).Select(p => picture(manifest, (string)p!)).ToList();
   }

   private static JsonArray reports(Document manifest)
   {
      (List<string> problems, OrderedDictionary<string, AssetReport> found) = manifest.validate();
      return new JsonArray([
         new JsonArray(problems),
         new JsonObject().with(found.Select(r => (r.Key, (object?)r.Value.error)))]);
   }

   private static JsonArray look(Document manifest, string key, int animation)
   {
      JsonObject sprite = manifest.asset(key);
      List<SpriteStep> steps = SpriteSteps.steps(sprite, animation);
      (long used, int limit) = SpriteSteps.tile_budget(sprite);
      CompiledSprite? compiled = manifest.compile_asset(sprite).sprite;
      return new JsonArray([
         new JsonArray(steps.Select(s => numbers([s.frame, s.duration, s.flips]))),
         numbers(SpriteSteps.timeline(sprite, animation).Select(s => s.frame)),
         SpriteSteps.total_duration(sprite, animation), used, (long)limit,
         SpriteSteps.frames_to_ms(SpriteSteps.total_duration(sprite, animation)),
         new JsonArray(Enumerable.Range(0, compiled?.frames ?? 0)
                                 .Select(f => digest(SpritePicture.frame_image(compiled!, f))))]);
   }

   private static JsonArray grid_look(Document manifest, string key)
   {
      JsonObject grid = manifest.asset(key);
      (CompiledSprite? cells, string? error) = GridSprite.cell_frames(manifest, key);
      CompiledSprite? compiled = manifest.compile_asset(grid).sprite;
      JsonArray walks = [];

      for (int i = 0; compiled is not null && i < GridSprite.animations(grid).Count; i++)
      {
         foreach (string direction in DirectionGrid.DIRECTIONS)
         {
            walks.Add(GridSprite.compiled_index(grid, i, direction) is int index
                         ? new JsonArray(GridSprite.timeline(compiled, index).Select(s => numbers([s.frame, s.flips])))
                         : null);
         }
      }

      return new JsonArray([
         GridSprite.is_grid(grid), (long)GridSprite.columns(grid), new JsonArray(GridSprite.rows(grid)), error,
         (long?)compiled?.grid?.saved, walks,
         new JsonArray(Enumerable.Range(0, cells?.frames ?? 0)
                                 .Select(f => digest(SpritePicture.frame_image(cells!, f, f % (1 + 1)))))]);
   }

   private static JsonArray tables(Document manifest)
   {
      Dictionary<string, Document> open = AssetTables.table_set(manifest).DistinctBy(t => t.path).ToDictionary(
         t => t.path, t => Document.open(t.path, AssetExpansion.TABLE_SCHEMA));
      return new JsonArray([
         new JsonArray(AssetTables.table_set(manifest).Select(
            t => new JsonArray([t.label, t.language, Path.GetFileName(t.owner), t.is_listed]))),
         new JsonArray(AssetTables.languages(manifest)), AssetTables.language_problem(manifest),
         AssetTables.build_language(manifest), new JsonArray(AssetTables.fonts(manifest).Select(f => f.label)),
         new JsonObject().with(AssetTables.missing_translations(open)
                                          .Select(m => (m.Key, (object?)new JsonArray(m.Value)))),
         new JsonArray(AssetTables.fallback_keys(open, "de", "en"))]);
   }

   private static List<CreditsPage> credits(object? pages)
   {
      return ((JsonArray)pages!).OfType<JsonArray>().Select(p =>
                                                            new CreditsPage((string)p[A]!, (string)p[B]!)).ToList();
   }

   private static JsonArray credits_list(IEnumerable<CreditsPage> pages)
   {
      return new JsonArray(pages.Select(p => new JsonArray([p.heading, p.names])));
   }
}
