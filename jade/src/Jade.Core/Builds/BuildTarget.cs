using Jade.Core.Json;
using Jade.Core.Packages;

namespace Jade.Core.Builds;

/// <summary>A system a game can be built for on this computer: a target package as the editor shows it.</summary>
/// <param name="package">The package.</param>
internal sealed record BuildTarget(TargetPackage package)
{
   /// <summary>The targets of this computer, its own first.</summary>
   public static readonly IReadOnlyList<BuildTarget> all =
      TargetPackages.games.Where(package => package.builds_on(TargetPackages.system))
                    .Select(package => new BuildTarget(package)).ToList();

   /// <summary>Its id. This computer's own target has the engine's name for it, which is the same on every system.
   /// </summary>
   public string id => is_native ? package.platform : package.id;

   /// <summary>Its name for the user.</summary>
   public string title => is_native ? $"This PC ({package.name})" : package.name;

   /// <summary>Whether its result starts itself.</summary>
   public bool is_native => package.is_native;

   /// <summary>The endings the built program's file may have, the best one first.</summary>
   public IReadOnlyList<string> endings { get; } =
      package.data.array("outputs")!.objects().Where(output => output.get("run") is true)
             .Select(output => output.text("suffix")!).ToList();

   /// <summary>The engine's preset of a build with or without what debugging needs.</summary>
   public string preset_of(bool is_debug) => package.data.child("presets")!.text(is_debug ? "debug" : "release")!;
}
