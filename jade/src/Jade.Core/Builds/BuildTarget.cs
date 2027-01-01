namespace Jade.Core.Builds;

/// <summary>What starts a built game.</summary>
internal enum RunKind
{
   /// <summary>It starts itself.</summary>
   Native,

   /// <summary>A GBA emulator.</summary>
   Gba,

   /// <summary>A Dreamcast emulator.</summary>
   Dreamcast,
}

/// <summary>A system a game can be built for on this computer.</summary>
/// <param name="id">The engine's name for it.</param>
/// <param name="title">Its name for the user.</param>
/// <param name="preset">The start of the names of the engine's presets for it.</param>
/// <param name="run_kind">What starts the result.</param>
/// <param name="endings">The endings the built program's file may have, the best one first.</param>
internal sealed record BuildTarget(string id, string title, string preset, RunKind run_kind,
                                   params IReadOnlyList<string> endings)
{
   /// <summary>The targets of this computer, its own first.</summary>
   public static readonly IReadOnlyList<BuildTarget> all =
   [
      OperatingSystem.IsWindows() ? new("desktop", "This PC (Windows)", "windows", RunKind.Native, ".exe")
         : new("desktop", OperatingSystem.IsMacOS() ? "This PC (macOS)" : "This PC (Linux)",
            "desktop", RunKind.Native, ""),
      new("gba", "Game Boy Advance", "gba", RunKind.Gba, ".gba"),
      .. OperatingSystem.IsWindows() ? (BuildTarget[])[]
         : [new("dreamcast", "Dreamcast", "dc", RunKind.Dreamcast, ".cdi", ".elf")],
   ];

   /// <summary>The engine's preset of a build with or without what debugging needs.</summary>
   public string preset_of(bool is_debug) => $"{preset}-{(is_debug ? "debug" : "release")}";
}
