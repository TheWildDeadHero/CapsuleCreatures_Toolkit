using System.Collections.Frozen;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Assets;

/// <summary>What an asset manifest is compiled with, besides itself.</summary>
public sealed record AssetOptions
{
   /// <summary>The game's code page.</summary>
   public CodePage page { get; init; } = CodePage.DEFAULT;

   /// <summary>The game's placeholders, or null when it declares none.</summary>
   public FieldText? field { get; init; }

   /// <summary>The build's language, or null for the manifest's.</summary>
   public string? language { get; init; }

   /// <summary>Imported pictures no file holds yet, by manifest path.</summary>
   public IReadOnlyDictionary<string, PixelImage>? unsaved { get; init; }

   /// <summary>Collects the files read, or null.</summary>
   public ICollection<string>? files { get; init; }
}

/// <summary>Compiles asset manifests (capsule.assets/1) like the engine's asset_compiler.py.</summary>
public static class AssetCompiler
{
   /// <summary>The schema of an asset manifest.</summary>
   public const string SCHEMA = "capsule.assets/1";

   private const int MAX_LIST_ITEMS = 0xFFFF;
   private const string EXTENSION_KEY = "ext";

   private static readonly OrderedDictionary<string, (AssetKind kind, FrozenSet<string> keys)> kinds = new()
   {
      ["background"] = (AssetKind.Background, BackgroundCompiler.KEYS),
      ["sprite"] = (AssetKind.Sprite, SpriteCompiler.KEYS),
      ["text"] = (AssetKind.Text, ["key", "kind", "text"]),
      ["list"] = (AssetKind.List, ["key", "kind", "items"]),
      ["font"] = (AssetKind.Font, ["key", "kind", "font"]),
      ["door"] = (AssetKind.Door, DoorCompiler.KEYS),
      ["text_box"] = (AssetKind.TextBox, TextBoxCompiler.KEYS),
      ["tiles"] = (AssetKind.Tiles, ScreenAssetCompiler.TILES_KEYS),
      ["tilemap"] = (AssetKind.Tilemap, ScreenAssetCompiler.TILEMAP_KEYS),
      ["palette"] = (AssetKind.Palette, ScreenAssetCompiler.PALETTE_KEYS),
   };

   /// <summary>The kinds of asset, by their manifest names.</summary>
   public static IReadOnlyList<string> KINDS { get; } = kinds.Keys.ToList();

   /// <summary>Compiles a manifest.</summary>
   /// <param name="manifest">The manifest; it stays as it is.</param>
   /// <param name="folder">Its folder.</param>
   /// <param name="options">What else counts, or null for the defaults.</param>
   public static CompiledAssets compile(JsonObject manifest, string folder, AssetOptions? options = null)
   {
      options ??= new AssetOptions();

      if (manifest.text("schema") != SCHEMA)
      {
         throw new ManifestError($"schema must be '{SCHEMA}'");
      }

      (JsonObject expanded, List<TableText> all_texts) = AssetExpansion.expand(manifest, folder, options.files);
      List<TableText> texts = AssetExpansion.select(all_texts, expanded, options.language);
      CompiledAssets compiled = new();
      Dictionary<uint, string> seen = [];

      foreach ((string key, List<int> codes) in TableTextCompiler.compile(texts, options.page, options.field,
                                                                          compiled.fit, options.files))
      {
         add(compiled, seen, AssetKind.Text, key, key, compiled.texts.Count);
         compiled.texts.Add(codes);
      }

      AssetInput input = new(folder, options.unsaved, options.files);
      JsonArray assets = expanded.array("assets")!;

      for (int n = 0; n < assets.Count; n++)
      {
         compile_asset(compiled, seen, assets[n], n, expanded.child("palettes")!, input, options);
      }

      compiled.entries.Sort((a, b) => a.key.CompareTo(b.key));
      check_box_fonts(compiled);
      return compiled;
   }

   private static void add(CompiledAssets compiled, Dictionary<uint, string> seen, AssetKind kind, object? key,
                           string where, int index)
   {
      uint hash = AssetInput.key_of(key, where);

      if (seen.TryGetValue(hash, out string? other))
      {
         throw new ManifestError($"{where}: key collides with {JsonText.repr(other)}");
      }

      seen[hash] = (string)key!;
      compiled.entries.Add(new AssetEntry(hash, kind, index, (string)key!));
   }

   private static void compile_asset(CompiledAssets compiled, Dictionary<uint, string> seen, object? value, int n,
                                     JsonObject palettes, AssetInput input, AssetOptions options)
   {
      if (value is not JsonObject given)
      {
         throw new ManifestError($"asset {n}: expected an object");
      }

      string where = $"asset {n} ({JsonText.repr(given.get("key"))})";

      if (given.text("kind") is not string name ||
          !kinds.TryGetValue(name, out (AssetKind kind, FrozenSet<string> keys) of))
      {
         throw new ManifestError($"{where}: kind must be one of {string.Join(", ", KINDS)}");
      }

      // Plugins' blocks are checked on their own.
      given.Remove(EXTENSION_KEY);
      JsonObject asset = Manifests.check_keys(given, of.keys, where);
      object? key = asset.get("key");

      switch (of.kind)
      {
         case AssetKind.Background:
            add(compiled, seen, of.kind, key, where, compiled.backgrounds.Count);
            add_background(compiled, BackgroundCompiler.compile(asset, palettes, where));
            break;

         case AssetKind.Sprite:
            add(compiled, seen, of.kind, key, where, compiled.sprites.Count);
            compiled.sprites.Add(compile_sprite(asset, palettes, input, where));
            break;

         case AssetKind.Door:
            add(compiled, seen, of.kind, key, where, compiled.doors.Count);
            compiled.doors.Add(DoorCompiler.compile(asset, input, where));
            break;

         case AssetKind.Text:
            add(compiled, seen, of.kind, key, where, compiled.texts.Count);
            compiled.texts.Add(TableTextCompiler.encode(asset.get("text"), where, options.page, options.field));
            break;

         case AssetKind.Font:
            add(compiled, seen, of.kind, key, where, compiled.fonts.Count);
            compiled.fonts.Add(compile_font(asset, input, options.page, where));
            break;

         case AssetKind.TextBox:
            add(compiled, seen, of.kind, key, where, compiled.text_boxes.Count);
            compiled.text_boxes.Add(TextBoxCompiler.compile(asset, input, where));
            break;

         case AssetKind.Tiles:
            add(compiled, seen, of.kind, key, where, compiled.tiles.Count);
            compiled.tiles.Add(ScreenAssetCompiler.compile_tiles(asset, input, where));
            break;

         case AssetKind.Tilemap:
            add(compiled, seen, of.kind, key, where, compiled.tilemaps.Count);
            compiled.tilemaps.Add(ScreenAssetCompiler.compile_tilemap(asset, input, where));
            break;

         case AssetKind.Palette:
            add(compiled, seen, of.kind, key, where, compiled.palettes.Count);
            compiled.palettes.Add(ScreenAssetCompiler.compile_palette(asset, where));
            break;

         default:
            add(compiled, seen, of.kind, key, where, compiled.lists.Count);
            compiled.lists.Add(compile_list(asset, where));
            break;
      }
   }

   /// <summary>Compiles a sprite in either layout.</summary>
   public static CompiledSprite compile_sprite(JsonObject asset, JsonObject palettes, AssetInput input, string where)
   {
      object? layout = asset.get("layout");

      if (layout is not (null or DirectionGrid.LAYOUT))
      {
         throw new ManifestError($"{where}: layout is '{DirectionGrid.LAYOUT}' (or left out)");
      }

      if (layout is not null)
      {
         return DirectionGrid.compile(asset, palettes, input, where);
      }

      foreach (string key in (string[])["grid", "rows", "columns"])
      {
         if (asset.ContainsKey(key))
         {
            throw new ManifestError($"{where}: {key} belongs to a direction grid (\"layout\": " +
                                    $"\"{DirectionGrid.LAYOUT}\")");
         }
      }

      return SpriteCompiler.compile(asset, palettes, input, where);
   }

   /// <summary>The second form of a background follows the first; they point at each other.</summary>
   private static void add_background(CompiledAssets compiled, List<CompiledBackground> forms)
   {
      int first = compiled.backgrounds.Count;
      compiled.backgrounds.AddRange(forms.Count == 1 ? forms
                                       : [forms[0] with { other = first + 1 }, forms[1] with { other = first }]);
   }

   private static CompiledFont compile_font(JsonObject asset, AssetInput input, CodePage page, string where)
   {
      return asset.get("font") is string path
         ? AssetInput.at(where, () => FontCompiler.compile(input.file(path), page))
         : throw new ManifestError($"{where}: a font asset names its capsule.font/2 file");
   }

   private static CompiledList compile_list(JsonObject asset, string where)
   {
      if (asset.get("items") is not JsonArray { Count: >= 1 and <= MAX_LIST_ITEMS } items)
      {
         throw new ManifestError($"{where}: a list needs 1-65535 asset keys");
      }

      List<uint> keys = items.Select((item, i) => AssetInput.key_of(item, $"{where} item {i}")).ToList();
      return new CompiledList(keys, items.Select(PythonValues.text_of).ToList());
   }

   /// <summary>The fonts of the text box styles must be assets of the same table.</summary>
   private static void check_box_fonts(CompiledAssets compiled)
   {
      if (compiled.text_boxes.Count == 0)
      {
         return;
      }

      Dictionary<uint, int> fonts = compiled.font_places();

      foreach (CompiledTextBox box in compiled.text_boxes)
      {
         foreach ((int number, uint font) in box.fonts)
         {
            check(font, $"{box.key} fonts {number}");
         }
      }

      foreach (CompiledTextBox box in compiled.text_boxes)
      {
         check(box.font, box.key);
      }

      void check(uint font, string where)
      {
         if (!fonts.ContainsKey(font))
         {
            throw new ManifestError($"{where}: names a font that is no font asset of this manifest");
         }
      }
   }
}
