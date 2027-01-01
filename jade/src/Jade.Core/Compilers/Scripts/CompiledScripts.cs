namespace Jade.Core.Compilers.Scripts;

/// <summary>Something the compiler has to say about a source.</summary>
/// <param name="is_error">Whether it stops the build; else it is a warning.</param>
/// <param name="message">What.</param>
/// <param name="file">The source, or empty for the manifest.</param>
/// <param name="line">The line from 1, or 0 without a place.</param>
/// <param name="column">The column from 1, or 0.</param>
public sealed record ScriptMessage(bool is_error, string message, string file, int line, int column)
{
   /// <summary>The place and the message, as the engine's compiler prints them.</summary>
   public string text => $"{ScriptPlace.text(file, line, column)}: {(is_error ? "error" : "warning")}: {message}";
}

/// <summary>Where a script's code is.</summary>
public sealed record CompiledScript(int offset, int length, bool waits);

/// <summary>Where a variable is kept, and its range.</summary>
public sealed record CompiledVariable(long lowest, long highest, int offset, int lifetime, int width);

/// <summary>What a map runs.</summary>
public sealed record CompiledMapScripts(uint key, int first, int count, string name);

/// <summary>When a map runs a script.</summary>
public sealed record CompiledTrigger(int script, int condition, int first_read, int reads, int kind);

/// <summary>What a placeholder prints.</summary>
public sealed record CompiledPlaceholder(int kind, long value, int index, int text);

/// <summary>A game's scripts as the engine holds them.</summary>
public sealed record CompiledScripts
{
   /// <summary>The code of all scripts.</summary>
   public required byte[] code { get; init; }

   /// <summary>The scripts, the maps' conditions last.</summary>
   public required IReadOnlyList<CompiledScript> scripts { get; init; }

   /// <summary>Their names.</summary>
   public required IReadOnlyList<string> names { get; init; }

   /// <summary>The codes of the texts written in the sources.</summary>
   public required IReadOnlyList<int> text { get; init; }

   /// <summary>The number of the first flag of each lifetime, and how many there are.</summary>
   public required IReadOnlyList<int> flag_first { get; init; }

   /// <summary>The bytes of the flags of each lifetime.</summary>
   public required IReadOnlyList<int> flag_bytes { get; init; }

   /// <summary>The bytes of the variables of each lifetime.</summary>
   public required IReadOnlyList<int> var_bytes { get; init; }

   /// <summary>The variables.</summary>
   public required IReadOnlyList<CompiledVariable> variables { get; init; }

   /// <summary>The maps with scripts, by their keys.</summary>
   public required IReadOnlyList<CompiledMapScripts> maps { get; init; }

   /// <summary>What the maps run.</summary>
   public required IReadOnlyList<CompiledTrigger> triggers { get; init; }

   /// <summary>The flags and variables the conditions read.</summary>
   public required IReadOnlyList<int> reads { get; init; }

   /// <summary>The flags' names, by their numbers.</summary>
   public required IReadOnlyList<string> flag_names { get; init; }

   /// <summary>The variables' names, by their numbers.</summary>
   public required IReadOnlyList<string> variable_names { get; init; }

   /// <summary>The natives' names, by their numbers.</summary>
   public required IReadOnlyList<string> natives { get; init; }

   /// <summary>The placeholders.</summary>
   public required IReadOnlyList<CompiledPlaceholder> placeholders { get; init; }

   /// <summary>The bytes of the name slots.</summary>
   public required int name_bytes { get; init; }

   /// <summary>How many scripts the sources declare.</summary>
   public required int script_count { get; init; }

   /// <summary>The scripts that use self switches.</summary>
   public required IReadOnlyList<string> self_users { get; init; }

   /// <summary>The bytes of a save; what lasts for a session is not saved.</summary>
   public int save_bytes => flag_bytes.SkipLast(1).Sum() + var_bytes.SkipLast(1).Sum() + name_bytes;
}
