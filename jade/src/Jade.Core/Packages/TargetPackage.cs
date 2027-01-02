using Jade.Core.Json;

namespace Jade.Core.Packages;

/// <summary>
/// A target package (peridot/README.md): what a game can be built for, as its target.json says it, with what it takes
/// from the package it extends.
/// </summary>
/// <param name="data">The manifest.</param>
internal sealed record TargetPackage(JsonObject data)
{
   /// <summary>A key for every system, beside the systems' names.</summary>
   public const string ANY_SYSTEM = "any";

   private const string GAME = "game";
   private const string NATIVE = "native";

   /// <summary>The order of a package that names none: after the others.</summary>
   private const long LAST_ORDER = 1000;

   /// <summary>Keys a package never takes from the one it extends.</summary>
   private static readonly string[] own_keys =
      ["schema", "id", "name", "version", "api", "kind", "extends", "default_for_new_games", "docs", "order"];

   /// <summary>The package's id.</summary>
   public string id => data.text("id")!;

   /// <summary>Its name for the user.</summary>
   public string name => data.text("name")!;

   /// <summary>The engine's name for what it builds for; several packages can share one.</summary>
   public string platform => data.text("platform")!;

   /// <summary>Whether a game can choose it; other packages are only extended.</summary>
   public bool is_game => data.text("kind") == GAME;

   /// <summary>Whether its result is a program for this computer, which starts itself.</summary>
   public bool is_native => run.text("kind") == NATIVE;

   /// <summary>Its place among the targets.</summary>
   public long order => data.integer("order", LAST_ORDER);

   /// <summary>How its result is started.</summary>
   public JsonObject run => data.child("run") ?? [];

   /// <summary>What building for it takes.</summary>
   public JsonObject toolchain => data.child("toolchain") ?? [];

   /// <summary>What a game may use on it.</summary>
   public JsonObject limits => data.child("limits") ?? [];

   /// <summary>Whether a system can build for it.</summary>
   public bool builds_on(string system) => data.array("hosts")?.Contains(system) ?? false;

   /// <summary>The package with everything it does not say itself taken from another.</summary>
   public TargetPackage extending(TargetPackage other)
   {
      JsonObject shared = new(other.data.Where(entry => !own_keys.Contains(entry.Key)));
      return new TargetPackage(merged(shared, data));
   }

   /// <summary>Objects merge key by key, all else is replaced.</summary>
   private static JsonObject merged(JsonObject below, JsonObject own)
   {
      JsonObject found = new(below);

      foreach ((string key, object? value) in own)
      {
         found[key] = below.get(key) is JsonObject lower && value is JsonObject upper ? merged(lower, upper) : value;
      }

      return found;
   }
}
