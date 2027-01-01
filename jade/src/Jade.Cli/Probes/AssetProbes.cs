using Jade.Core.Compilers.Assets;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Cli.Probes;

/// <summary>The asset compiler (the engine's tools/asset_compiler.py).</summary>
internal static class AssetProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("assets.compile", request =>
      {
         CodePage page = page_of(request);
         List<string> files = [];
         CompiledAssets compiled = AssetCompiler.compile(request.child("manifest")!, request.text("folder")!,
                                                         new AssetOptions
         {
            page = page, field = FieldText.load(request.text("scripts"), page), language = request.text("language"),
            files = files,
         });
         return new JsonObject
         {
            ["source"] = AssetSource.write("assets.json", compiled), ["fit"] = fit_of(compiled.fit),
            ["files"] = new JsonArray(files.Distinct().Order(StringComparer.Ordinal)),
            ["bytes"] = (long)AssetSource.graphics_bytes(compiled),
            ["saved"] = new JsonArray(compiled.sprites.Select(s => (object?)(long?)s.grid?.saved)),
         };
      });
      table.add("assets.expand", request =>
      {
         (JsonObject manifest, List<TableText> texts) = AssetExpansion.expand(request.child("manifest")!,
                                                                              request.text("folder")!);
         return new JsonArray([manifest, new JsonArray(texts.Select(t => t.key))]);
      });
   }

   /// <summary>The code page a request names by its file, or the engine's.</summary>
   public static CodePage page_of(JsonObject request)
   {
      return request.text("page") is string path ? CodePage.load(path) : CodePage.DEFAULT;
   }

   private static JsonObject fit_of(FitReport fit)
   {
      return new JsonObject
      {
         ["checked"] = (long)fit.is_checked, ["over"] = (long)fit.over,
         ["with_placeholders"] = (long)fit.with_placeholders,
         ["lines"] = new JsonArray(fit.lines.Select(l => new JsonObject
         {
            ["key"] = l.key, ["line"] = (long)l.line, ["width"] = (long)l.width, ["box"] = (long)l.box,
            ["with_placeholders"] = l.has_placeholders,
         })),
      };
   }
}
