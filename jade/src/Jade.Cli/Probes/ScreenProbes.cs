using Jade.Core.Assets;
using Jade.Core.Assets.Screens;
using Jade.Core.Assets.Screens.Plans;
using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Cli.Probes.EditRun;

namespace Jade.Cli.Probes;

/// <summary>Probes of the graphics of screens and of screen plans.</summary>
internal static class ScreenProbes
{
   private const int A = 0;
   private const int B = 1;
   private const int C = 2;
   private const int D = 3;
   private const int E = 4;
   private const int F = 5;
   private const int G = 6;
   private const int H = 7;

   private static readonly Dictionary<string, EditOperation> graphics = new()
   {
      ["new"] = (d, a) => text(a, A) switch
      {
         ScreenGraphics.TILES => ScreenGraphics.new_tiles(d, text(a, B)),
         ScreenGraphics.TILEMAP => ScreenGraphics.new_tilemap(d, text(a, B)),
         _ => ScreenGraphics.new_palette(d, text(a, B)),
      },
      ["fields"] = (d, a) => nothing(() => ScreenGraphics.set_fields(
         d, text(a, A), ((JsonObject)a[B]!).Select(f => (f.Key, f.Value)).ToArray())),
      ["shapes"] = (d, a) => nothing(() => ScreenGraphics.set_shapes(d, text(a, A), a[B])),
      ["color"] = (d, a) => nothing(() => ScreenGraphics.set_color(d, text(a, A), number(a, B), a[C])),
      ["banks"] = (d, a) => nothing(() => ScreenGraphics.set_banks(d, text(a, A), number(a, B))),
      ["to_cells"] = (d, a) => nothing(() => ScreenGraphics.to_cells(d, text(a, A))),
      ["paint"] = (d, a) => nothing(() => ScreenGraphics.paint(d, text(a, A), number(a, B), number(a, C), number(a, D),
                                                               number(a, E), number(a, F), number(a, G))),
      ["rows"] = (d, a) => nothing(() => ScreenGraphics.set_rows(d, text(a, A), number(a, B))),
      ["import"] = (d, a) =>
         new JsonArray(ScreenImages.import(d, text(a, A), Path.Combine(d.folder, text(a, B)), a[C] is true,
                                                               number(a, D))),
      ["export"] = (d, a) => nothing(() => ScreenImages.export(d, text(a, A), Path.Combine(d.folder, text(a, B)),
                                                               a[C] as string, number(a, D))),
      ["preview"] = (d, a) => digest(ScreenPictures.preview(d, text(a, A), a[B] as string, number(a, C), a[D] as string,
                                                            number(a, E))),
      ["rename"] = (d, a) => nothing(() => d.rename_asset(text(a, A), text(a, B))),
      ["remove"] = (d, a) => nothing(() => d.remove_asset(text(a, A))),
   };

   private static readonly Dictionary<string, EditOperation> plans = new()
   {
      ["add"] = (d, a) => (long)PlanEdits.add_item(d, text(a, A),
                                                   ((JsonObject)a[B]!).Select(f => (f.Key, f.Value)).ToArray()),
      ["set"] = (d, a) => nothing(() => PlanEdits.set_item(d, text(a, A), number(a, B), text(a, C), a[D])),
      ["remove"] = (d, a) => nothing(() => PlanEdits.remove_item(d, text(a, A), number(a, B))),
      ["move"] = (d, a) => (long)PlanEdits.move_item(d, text(a, A), number(a, B), number(a, C)),
      ["mode"] = (d, a) => nothing(() => PlanEdits.set_mode(d, number(a, A))),
      ["name"] = (d, a) => nothing(() => PlanEdits.set_name(d, text(a, A))),
      ["steps"] = (d, a) => nothing(() => PlanEdits.set_steps(d, texts(a[A])!)),
      ["transition"] = (d, a) => nothing(() => PlanEdits.set_transition(d, text(a, A), a[B])),
      ["style"] = (d, a) => nothing(() => PlanEdits.set_fade_style(d, a[A] is not JsonArray s ? null
         : new FadeStyle(number(s, A), number(s, B), s[C] is true, text(s, D)))),
      ["exit"] = (d, a) => nothing(() => PlanEdits.set_exit(d, text(a, A), text(a, B))),
      ["check"] = (d, a) => new JsonArray(PlanChecks.check(new ScreenPlan(d.data), manifest_of(d), a[A] is true)
                                                    .Select(p => p.ToString())),
      ["lines"] = (d, a) =>
         new JsonArray(new PlanMemory(new ScreenPlan(d.data), new PlanAssets(manifest_of(d)), a[A] is true)
                                             .lines()),
      ["draw"] = (d, a) => draw(d, a),
      ["exit_frames"] = (d, _) => new JsonArray(new ScreenPlan(d.data) is var p ? p.exit.frames(p.out_calls).Select(
         f => new JsonArray([(long)f.frame, f.text])) : []),
      ["export"] = (d, _) => PlanExport.header(new ScreenPlan(d.data), Path.GetFileName(d.path)),
      ["storage"] = (d, _) => new ScreenPlan(d.data).window_tiles,
   };

   /// <summary>Adds the probes to a table.</summary>
   public static void add(ProbeTable table)
   {
      table.add("screens.graphics", request => run(request, graphics));
      table.add("screens.plan", request => run(request, plans));
      table.add("screens.entry", request => (long)MapEntry.parse(request.text("text")!, request.get("affine") is true));
      table.add("screens.entry_text", request => MapEntry.text_of((int)request.integer("entry", 0),
                                                                  request.get("affine") is true));
      table.add("screens.fade", request => fade(request));
      table.add("screens.fields", _ =>
                new JsonArray(PlanFields.SECTIONS.SelectMany(PlanFields.of).Select(f => new JsonArray([
         f.key, f.missing, f.help, (long)f.lowest, (long)f.highest,
         f.words is null ? f.asset_kind : string.Join(',', f.words())]))));
      table.add("screens.files", files);
   }

   private static Document manifest_of(Document plan) => Document.open(PlanFiles.manifest_of(plan), "capsule.assets/1");

   private static string draw(Document document, JsonArray a)
   {
      ScreenPlan plan = new(document.data);
      FadeState? fade = a[B] is string which ? plan.fade_at(which, number(a, C)) : null;
      return digest(PlanPicture.draw(plan, manifest_of(document), a[A] is true, fade, a[D] is true));
   }

   private static JsonArray fade(JsonObject request)
   {
      JsonArray style = request.array("style")!;
      PlanFade? fade = PlanFade.of(request.get("fade"));
      return new JsonArray((fade?.frames(new FadeStyle(number(style, A), number(style, B), style[C] is true,
                                                       text(style, D))) ?? [])
         .Select(f => new JsonArray([(long)f.background, (long)f.sprites,
                                     (long)PlanFade.blend((int)request.integer("from", 0),
                                                          (int)request.integer("to", 0),
                                                          f.background, text(style, D))])));
   }

   private static JsonObject files(JsonObject request)
   {
      Document manifest = Document.open(request.text("path")!, "capsule.assets/1");
      string made = PlanFiles.create(manifest, request.text("name")!);
      return new JsonObject
      {
         ["text"] = File.ReadAllText(made),
            ["manifest"] = PlanFiles.manifest_of(Document.open(made, ScreenPlan.SCHEMA)),
         ["files"] = new JsonArray(PlanFiles.of(manifest)),
      };
   }

   private static int number(JsonArray arguments, int at) => (int)(long)arguments[at]!;
}
