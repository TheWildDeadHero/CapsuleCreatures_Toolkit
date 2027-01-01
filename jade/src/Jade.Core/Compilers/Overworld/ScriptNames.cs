using Jade.Core.Compilers.Scripts;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Overworld;

/// <summary>A variable the scripts declare.</summary>
/// <param name="id">Its number.</param>
/// <param name="lowest">Its smallest value.</param>
/// <param name="highest">Its largest value.</param>
public sealed record ScriptVariable(int id, long lowest, long highest);

/// <summary>
/// The names of a game's scripts, flags and variables, for the parts of a world that use them, from a compile of the
/// scripts as they are saved.
/// </summary>
public sealed class ScriptNames
{
   private readonly OrderedDictionary<string, int> script_ids = [];
   private readonly OrderedDictionary<string, int> flag_ids = [];
   private readonly OrderedDictionary<string, ScriptVariable> declared_variables = [];

   private ScriptNames(string? source)
   {
      this.source = source;
   }

   private ScriptNames(string source, ScriptCompiler compiler, CompiledScripts made) : this(source)
   {
      List<string> numbered = made.flag_names.ToList();

      foreach (string flag in compiler.flags.Keys)
      {
         flag_ids[flag] = numbered.IndexOf(flag);
      }

      foreach ((int id, string script) in made.names.Take(made.script_count).Index())
      {
         script_ids[script] = id;
      }

      foreach ((int id, string variable) in made.variable_names.Index())
      {
         declared_variables[variable] = new ScriptVariable(id, made.variables[id].lowest, made.variables[id].highest);
      }

      waiting = script_ids.Where(script => made.scripts[script.Value].waits).Select(script => script.Key).ToHashSet();
      self_users = made.self_users.ToHashSet();
      files = compiler.files;
   }

   /// <summary>The names of a world without a scripts manifest: none, and using one is refused.</summary>
   public static ScriptNames none { get; } = new(null);

   /// <summary>Takes every script and flag: for edits of rules whose scripts are checked later.</summary>
   public static ScriptNames any { get; } = new("") { takes_any = true };

   private bool takes_any { get; init; }

   /// <summary>The scripts manifest's file name, or null without one.</summary>
   public string? source { get; }

   /// <summary>The scripts, in order.</summary>
   public IReadOnlyList<string> scripts => script_ids.Keys;

   /// <summary>The flags, in order.</summary>
   public IReadOnlyList<string> flags => flag_ids.Keys;

   /// <summary>The variables, in order.</summary>
   public IReadOnlyDictionary<string, ScriptVariable> variables => declared_variables;

   /// <summary>Scripts that may wait, so they can't run at once.</summary>
   public IReadOnlySet<string> waiting { get; } = new HashSet<string>();

   /// <summary>Scripts that use the self switches of the object that runs them, themselves or through calls.</summary>
   public IReadOnlySet<string> self_users { get; } = new HashSet<string>();

   /// <summary>The files the scripts were read from, beside the manifest.</summary>
   public IReadOnlyList<string> files { get; } = [];

   /// <summary>Compiles a game's scripts for their names.</summary>
   /// <param name="path">The scripts manifest.</param>
   /// <param name="page">The characters of the texts, or null for the engine's.</param>
   internal static ScriptReading read(string path, CodePage? page = null)
   {
      ScriptBuild build;

      try
      {
         build = ScriptBuild.load(path, page: page);
      }
      catch (UnreadableFile e)
      {
         return new ScriptReading(path, null, e.Message, null);
      }

      return build.messages.FirstOrDefault(message => message.is_error) is ScriptMessage first
         ? new ScriptReading(path, null, null, first.text)
         : new ScriptReading(path, new ScriptNames(Path.GetFileName(path), build.program, build.result!), null, null);
   }

   /// <summary>A script's number.</summary>
   public int script(object? name, string where)
   {
      if (takes_any)
      {
         return name is string { Length: > 0 } ? 0 : throw new ManifestError($"{where}: a rule names its script");
      }

      need_source(where, "events run scripts; name the scripts manifest in the world (\"scripts\")");
      return name is string text && script_ids.TryGetValue(text, out int id) ? id : throw new ManifestError(
         $"{where}: unknown script {JsonText.repr(name)} (in {source})");
   }

   /// <summary>A flag's number.</summary>
   public int flag(object? name, string where)
   {
      if (takes_any)
      {
         return name is string { Length: > 0 } ? 0 : throw new ManifestError($"{where}: flag names a flag");
      }

      need_source(where, "flags come from the scripts manifest; name it in the world (\"scripts\")");
      return name is string text && flag_ids.TryGetValue(text, out int id) ? id : throw new ManifestError(
         $"{where}: unknown flag {JsonText.repr(name)} (in {source})");
   }

   /// <summary>A variable.</summary>
   public ScriptVariable variable(object? name, string where)
   {
      need_source(where, "variables come from the scripts manifest; name it in the world (\"scripts\")");
      return name is string text && declared_variables.TryGetValue(text, out ScriptVariable? found)
         ? found
         : throw new ManifestError($"{where}: unknown variable {JsonText.repr(name)} (in {source})");
   }

   private void need_source(string where, string message)
   {
      if (source is null)
      {
         throw new ManifestError($"{where}: {message}");
      }
   }
}

/// <summary>What reading a game's scripts for their names gave.</summary>
/// <param name="path">The scripts manifest.</param>
/// <param name="names">The names, or null when they cannot be used.</param>
/// <param name="unreadable">Why the manifest could not be read, or null.</param>
/// <param name="first_error">The compile's first error, or null.</param>
internal sealed record ScriptReading(string path, ScriptNames? names, string? unreadable, string? first_error)
{
   private string file => Path.GetFileName(path);

   /// <summary>Why there are no names, for the editor; null when there are.</summary>
   public string? problem => unreadable is not null ? $"cannot read {file}: {unreadable}"
      : first_error is not null ? $"{file} does not compile: {first_error}" : null;

   /// <summary>The names, for a world's compile.</summary>
   /// <exception cref="ManifestError">There are none.</exception>
   public ScriptNames required => names ?? throw new ManifestError(
      unreadable is not null ? $"world scripts: cannot read {path}: {unreadable}"
         : $"world scripts: {file} does not compile ({first_error}); fix the scripts first");
}
