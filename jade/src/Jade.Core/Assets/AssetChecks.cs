using Jade.Core.Assets.Sprites;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Assets;

/// <summary>What compiling one asset said.</summary>
/// <param name="key">The asset's key.</param>
/// <param name="error">Why it does not compile or fit, or null.</param>
/// <param name="compiled">What it compiled to, or null.</param>
public sealed record AssetReport(object? key, string? error, CompiledAssets? compiled)
{
   /// <summary>Whether the asset is fine.</summary>
   public bool ok => error is null;

   /// <summary>The compiled sprite, or null when it is none.</summary>
   public CompiledSprite? sprite => compiled?.sprites.FirstOrDefault();
}

/// <summary>Compiles the assets of an open manifest one by one, with images that are not saved yet.</summary>
public static class AssetChecks
{
   private const string OWN_PLACE = "asset 0 (";

   /// <summary>Compiles one asset of a manifest.</summary>
   /// <param name="manifest">The manifest: its palettes, folder and unsaved images.</param>
   /// <param name="asset">The asset, which may be a changed copy.</param>
   /// <param name="page">The game's code page, or null for the engine's.</param>
   public static AssetReport compile_asset(this Document manifest, JsonObject asset, CodePage? page = null)
   {
      if (asset.text("kind") == TextBoxFonts.KIND)
      {
         return compile_box(manifest, asset, page);
      }

      CompiledAssets compiled;

      try
      {
         compiled = compile_alone(manifest, asset, page);
      }
      catch (Exception e) when (e is ManifestError or IOException or UnauthorizedAccessException)
      {
         return new AssetReport(asset.get("key"), without_place(e.Message), null);
      }

      // The build checks this as well; it is said here first.
      if (compiled.sprites is [CompiledSprite sprite] && sprite.tiles_total > SpriteSteps.tiles_per_slot)
      {
         return new AssetReport(asset.get("key"), $"frames use {sprite.tiles_total} tiles; a sprite slot holds " +
                                                  $"{SpriteSteps.tiles_per_slot} (fewer frames, or a smaller size)",
                                compiled);
      }

      return new AssetReport(asset.get("key"), null, compiled);
   }

   /// <summary>Compiles every asset and finds keys that stand for the same asset.</summary>
   /// <returns>The clashing keys, and a report for each key.</returns>
   public static (List<string> problems, OrderedDictionary<string, AssetReport> reports) validate(
      this Document manifest, CodePage? page = null)
   {
      OrderedDictionary<string, AssetReport> reports = [];
      Dictionary<uint, object?> seen = [];
      List<string> problems = [];

      foreach (JsonObject asset in manifest.assets())
      {
         object? key = asset.get("key");
         reports[PythonValues.text_of(key)] = manifest.compile_asset(asset, page);

         if (AssetList.hash_of(key) is not uint hash)
         {
            continue;
         }

         if (seen.TryGetValue(hash, out object? other))
         {
            problems.Add($"{JsonText.repr(key)} has the same key as {JsonText.repr(other)}");
         }

         seen[hash] = key;
      }

      return (problems, reports);
   }

   private static AssetReport compile_box(Document manifest, JsonObject box, CodePage? page)
   {
      CompiledAssets compiled;

      try
      {
         compiled = new CompiledAssets();
         compiled.text_boxes.Add(TextBoxFonts.compile(box, manifest.folder));
      }
      catch (DocumentError e)
      {
         return new AssetReport(box.get("key"), e.Message, null);
      }

      List<string> known = TextBoxFonts.known(manifest);
      List<string> missing = TextBoxFonts.named(box).Where(font => !known.Contains(font)).ToList();
      return new AssetReport(box.get("key"), missing.Count == 0
                                ? null : $"names {string.Join(", ", missing)}: no font asset of this manifest",
                                   compiled);
   }

   private static CompiledAssets compile_alone(Document manifest, JsonObject asset, CodePage? page)
   {
      JsonObject alone = new()
      {
         ["schema"] = AssetCompiler.SCHEMA, ["palettes"] = manifest.data.get("palettes", new JsonObject()),
         ["assets"] = new JsonArray([asset]),
      };
      return AssetCompiler.compile(alone, manifest.folder,
                                   new AssetOptions { page = page ?? CodePage.DEFAULT, unsaved = manifest.pending });
   }

   /// <summary>A refusal without the place of the only asset: the report names it.</summary>
   private static string without_place(string message)
   {
      if (message.StartsWith(OWN_PLACE))
      {
         message = message[(message.IndexOf(')') + 1)..].TrimStart(' ', ':');
      }

      return message.Length > 0 ? message : "invalid";
   }
}
