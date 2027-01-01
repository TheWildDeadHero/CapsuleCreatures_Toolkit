using Jade.Core.Json;

namespace Jade.Core.Compilers.Extensions;

/// <summary>An operand of a command.</summary>
/// <param name="name">Its name.</param>
/// <param name="type">Its type.</param>
/// <param name="at">The byte it starts at, or null behind a list of any length.</param>
internal sealed record VmOperand(string name, string type, int? at);

/// <summary>A command of a virtual machine.</summary>
internal sealed record VmOp
{
   /// <summary>The number in the bytecode.</summary>
   public required int id { get; init; }

   public required string name { get; init; }

   /// <summary>generic, alias or native.</summary>
   public required string kind { get; init; }

   public required IReadOnlyList<VmOperand> operands { get; init; }

   /// <summary>The command's bytes, or null when they vary.</summary>
   public int? size { get; init; }

   /// <summary>A native's C++ function.</summary>
   public string symbol { get; init; } = "";

   /// <summary>Why a native is no alias.</summary>
   public string reason { get; init; } = "";

   /// <summary>What an alias runs, or a native could.</summary>
   public IReadOnlyList<JsonObject> steps { get; init; } = [];

   public bool waits { get; init; }

   public required string owner { get; init; }

   public long tier { get; init; }

   public IReadOnlyList<string> glitch { get; init; } = [];

   /// <summary>Whether it replaces a generic command.</summary>
   public bool overrides { get; init; }

   /// <summary>Whether a native's possible alias is proven.</summary>
   public string parity { get; init; } = "";

   /// <summary>Whether the game has the native.</summary>
   public bool implemented { get; init; } = true;

   /// <summary>The command as it is written.</summary>
   public required JsonObject raw { get; init; }
}

/// <summary>A game's commands for one table of a virtual machine (capsule.vm-ext/1).</summary>
internal sealed record VmManifest
{
   public const string NATIVE_TABLE = "native";
   public const string MAIN_TABLE = "main";
   public const string SCRIPT = "script";

   public required string path { get; init; }

   public required string vm { get; init; }

   public required string table { get; init; }

   public required string name { get; init; }

   /// <summary>The numbers its commands may have.</summary>
   public required (long first, long last) space { get; init; }

   /// <summary>The commands by their numbers.</summary>
   public SortedDictionary<int, VmOp> ops { get; } = [];

   /// <summary>Natives that are chosen by an operand of a command.</summary>
   public List<VmOp> sub_ops { get; } = [];

   /// <summary>The names of the references steps may use.</summary>
   public required IReadOnlySet<string> refs { get; init; }

   /// <summary>How the commands are run.</summary>
   public required JsonObject dispatch { get; init; }

   public string file => Path.GetFileName(path);

   public string key => key_of(vm, table);

   /// <summary>Whether it holds the natives of scripts.</summary>
   public bool has_script_natives => vm == SCRIPT && table == NATIVE_TABLE;

   public static string key_of(string vm, string table) => table == MAIN_TABLE ? vm : $"{vm}:{table}";
}
