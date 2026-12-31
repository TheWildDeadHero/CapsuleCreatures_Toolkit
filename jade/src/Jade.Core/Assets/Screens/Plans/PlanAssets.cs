using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Screens.Plans;

/// <summary>The compiled assets a plan names, each compiled once, and why one is missing.</summary>
/// <param name="manifest">The manifest.</param>
public sealed class PlanAssets(Document manifest)
{
   private readonly Dictionary<string, CompiledAssets?> compiled = [];
   private readonly Dictionary<string, string> problems = [];

   /// <summary>Tiles, or null when there are none.</summary>
   public CompiledTiles? tiles(string key) => find(key, ScreenGraphics.TILES)?.tiles.FirstOrDefault();

   /// <summary>A map, or null when there is none.</summary>
   public CompiledTilemap? tilemap(string key) => find(key, ScreenGraphics.TILEMAP)?.tilemaps.FirstOrDefault();

   /// <summary>A palette, or null when there is none.</summary>
   public CompiledPalette? palette(string key) => find(key, ScreenGraphics.PALETTE)?.palettes.FirstOrDefault();

   /// <summary>Why an asset asked for is missing, or null.</summary>
   public string? problem(string key) => problems.GetValueOrDefault(key);

   private CompiledAssets? find(string key, string kind)
   {
      if (key.Length == 0)
      {
         return null;
      }

      if (compiled.TryGetValue(key, out CompiledAssets? known))
      {
         return known;
      }

      CompiledAssets? found = null;

      if (manifest.find_asset(key) is not JsonObject asset)
      {
         problems[key] = "no such asset in the manifest";
      }
      else if (asset.text("kind") != kind)
      {
         problems[key] = $"is a {PythonValues.text_of(asset.get("kind"))}, not a {kind}";
      }
      else
      {
         AssetReport report = manifest.compile_asset(asset);
         found = report.ok ? report.compiled : null;

         if (found is null)
         {
            problems[key] = report.error ?? "does not compile";
         }
      }

      return compiled[key] = found;
   }
}
