namespace Jade.Core.Pages.Builds;

/// <summary>What a build makes and whether the game starts after it: one entry of the build type list.</summary>
/// <param name="id">Its name in the settings.</param>
/// <param name="title">Shown in the list and in messages.</param>
/// <param name="tip">What it does.</param>
internal sealed record BuildType(string id, string title, string tip)
{
   /// <summary>Makes the debug preset.</summary>
   public static readonly BuildType build = new("build", "Build", "Build the debug preset") { is_debug = true };

   /// <summary>Makes the release preset, for one target or all.</summary>
   public static readonly BuildType release = new("release", "Release build", "Build the release preset")
   {
      takes_all_targets = true,
   };

   /// <summary>Makes the debug preset, then starts the game.</summary>
   public static readonly BuildType test = new("test", "Build and test", "Build the debug preset and start it")
   {
      is_debug = true, runs = true,
   };

   /// <summary>Every type in the order of the list; the first is the default.</summary>
   public static readonly IReadOnlyList<BuildType> all = [build, release, test];

   /// <summary>Whether it makes the debug preset, and not the release preset.</summary>
   public bool is_debug { get; private init; }

   /// <summary>Whether it starts the result.</summary>
   public bool runs { get; private init; }

   /// <summary>Whether it can be made for all targets at once.</summary>
   public bool takes_all_targets { get; private init; }
}
