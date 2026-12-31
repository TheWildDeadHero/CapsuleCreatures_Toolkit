using Jade.Core.Compilers.Extensions;

namespace Jade.Core.Assets.Extensions;

/// <summary>A command with what is known about it.</summary>
/// <param name="manifest">The manifest that declares it.</param>
/// <param name="op">The command.</param>
internal sealed record VmRow(VmManifest manifest, VmOp op)
{
   /// <summary>How often the banks use it, or null when nothing says so.</summary>
   public long? uses { get; init; }

   /// <summary>A native's bytes on the device.</summary>
   public long? bytes { get; init; }

   /// <summary>The bytes of the package a script's native is in.</summary>
   public long? owner_bytes { get; init; }

   /// <summary>Whether the game has a script's native; null for others.</summary>
   public bool? implemented { get; init; }

   /// <summary>When a script's native is due.</summary>
   public string milestone { get; init; } = "";
}

/// <summary>What a table of commands comes to.</summary>
/// <param name="table">The table.</param>
/// <param name="ops">Its commands.</param>
/// <param name="generic">The engine's own.</param>
/// <param name="aliases">Those made of steps.</param>
/// <param name="natives">Those the game has code for.</param>
/// <param name="proven">Natives that could be aliases.</param>
/// <param name="unused">Those no bank uses, or null when nothing says so.</param>
internal sealed record VmSummary(string table, int ops, int generic, int aliases, int natives, int proven, int? unused)
{
   private const int PERCENT = 100;

   public int alias_percent => ops > 0 ? aliases * PERCENT / ops : 0;
}
