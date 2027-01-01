using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Scripts;

/// <summary>A compile of a game's scripts: its messages, and the code when nothing kept it from being made.</summary>
public sealed class ScriptBuild
{
   private readonly ScriptCompiler compiler;

   private ScriptBuild(ScriptCompiler compiler)
   {
      this.compiler = compiler;
   }

   /// <summary>What the compiler has to say, in its order.</summary>
   public IReadOnlyList<ScriptMessage> messages => compiler.messages;

   /// <summary>The files read.</summary>
   public IReadOnlyList<string> files => compiler.files;

   /// <summary>The compiled scripts; null when the manifest itself cannot be used. They may hold errors.</summary>
   public CompiledScripts? result => compiler.result;

   /// <summary>The compiler, for what else it knows of the sources.</summary>
   internal ScriptCompiler program => compiler;

   /// <summary>Compiles what a scripts manifest names.</summary>
   /// <param name="path">The manifest.</param>
   /// <param name="sources">Texts of sources that are not saved yet.</param>
   /// <param name="excluded">Opcodes the game leaves out.</param>
   /// <param name="page">The characters of the texts.</param>
   /// <exception cref="UnreadableFile">The manifest cannot be read.</exception>
   public static ScriptBuild load(string path, IReadOnlyDictionary<string, string>? sources = null,
                                  IEnumerable<string>? excluded = null, CodePage? page = null)
   {
      return new ScriptBuild(ScriptCompiler.compile(path, new ScriptInputs
      {
         sources = sources ?? new Dictionary<string, string>(), excluded = (excluded ?? []).ToHashSet(),
         page = page ?? CodePage.DEFAULT,
      }));
   }

   /// <summary>Compiles the scripts of a manifest that is open in the editor.</summary>
   /// <param name="manifest">The manifest.</param>
   /// <param name="folder">Its folder.</param>
   /// <param name="sources">The texts of its sources, by the names in the manifest.</param>
   /// <param name="bestiary">The game's bestiary manifest, or null.</param>
   public static ScriptBuild of(JsonObject manifest, string folder, IReadOnlyDictionary<string, string> sources,
                                string? bestiary = null)
   {
      ScriptInputs inputs = new() { folder = folder, sources = sources, bestiary = bestiary };
      return new ScriptBuild(ScriptCompiler.compile(
         manifest, inputs, (_, reason) => $"cannot read a manifest the scripts manifest names: {reason}"));
   }
}
