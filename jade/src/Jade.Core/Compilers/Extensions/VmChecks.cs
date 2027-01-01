using System.Text.RegularExpressions;
using Jade.Core.Compilers.Battles;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Extensions;

/// <summary>Checks commands against the game's sources and the banks that use them.</summary>
internal static partial class VmChecks
{
   private const string NATIVE = "native";
   private const string ANIM = "anim";
   private const string ID_PREFIX = "NATIVE_";

   private static readonly string[] anim_ops =
   [
      "end", "delay", "wait_visual", "wait_sound", "jump", "call", "return", "set_arg", "jump_if_arg_eq",
      "create_sprite",
      "create_task", "create_sound_task", "load_gfx", "unload_gfx", "play_se", "set_blend", "blend_off", "bg_show",
      "bg_scroll", "nop",
   ];

   /// <summary>What is wrong, and what could be better.</summary>
   public static (List<string> errors, List<string> warnings) of(
      IReadOnlyList<VmManifest> manifests, OrderedDictionary<string, OrderedDictionary<string, long>> usage)
   {
      List<string> warnings = manifests.SelectMany(one => one.ops.Values.Where(
         op => op.kind == NATIVE && op.parity == "proven").Select(
         op => $"{one.file}: native {op.name} ({VmManifestReader.shown(op.id)}) matches its proven alias candidate: " +
               "make it an alias and remove the native")).ToList();
      return ([.. manifests.SelectMany(in_sources), .. in_banks(manifests, usage)], warnings);
   }

   private static IEnumerable<string> in_banks(IReadOnlyList<VmManifest> manifests,
                                               OrderedDictionary<string, OrderedDictionary<string, long>> usage)
   {
      foreach ((string key, OrderedDictionary<string, long> ops) in usage)
      {
         HashSet<string> names = manifests.Where(one => one.key == key).SelectMany(one => one.ops.Values)
            .GroupBy(op => op.id).Select(one => one.Last().name).Concat(key == ANIM ? anim_ops : []).ToHashSet();

         foreach (string name in ops.Keys.Where(name => !names.Contains(name)).Order(PythonText.order))
         {
            yield return $"usage: {key} op {Checks.quote(name)} is emitted by a bank but not declared";
         }
      }
   }

   private static List<string> in_sources(VmManifest manifest)
   {
      List<string> files = VmManifestReader.texts(manifest.dispatch, "sources", manifest.file).Select(
         name => Path.Combine(Path.GetDirectoryName(manifest.path)!, name)).ToList();
      return files.Count == 0 ? [] : manifest.has_script_natives ? script_natives(manifest, files).ToList()
         : commands(manifest, files).ToList();
   }

   private static IEnumerable<string> commands(VmManifest manifest, List<string> files)
   {
      string prefix = Checks.shown(manifest.dispatch.get("native_prefix", ""));
      Dictionary<string, string> defined = functions(files, prefix, manifest.vm);

      foreach (VmOp op in manifest.ops.Values.Where(op => op.kind == NATIVE && !defined.ContainsKey(op.symbol)))
      {
         yield return $"{manifest.file}: native {op.name} ({VmManifestReader.shown(op.id)}): {op.symbol} is not " +
                      "defined in the sources";
      }

      HashSet<string> known = [.. manifest.ops.Values.Concat(manifest.sub_ops).Where(op => op.kind == NATIVE)
                                          .Select(op => op.symbol),
                                          .. VmManifestReader.texts(manifest.dispatch, "helpers", manifest.file)];

      foreach (string name in defined.Keys.Where(name => prefix.Length > 0
                                                 && !known.Contains(name)).Order(PythonText.order))
      {
         yield return $"{manifest.file}: {name} ({Path.GetFileName(defined[name])}) has no manifest entry";
      }
   }

   private static Dictionary<string, string> functions(List<string> files, string prefix, string vm)
   {
      string parameter = vm == ANIM ? "Player" : "Machine";
      Regex pattern = new($@"^\s*(?:static\s+)?void\s+({Regex.Escape(prefix)}\w*)\s*\(\s*" +
                          @"(?:\[\[\w+\]\]\s*)?(?:[\w:]*::)?" + parameter + @"\s*&[^;\n]*$", RegexOptions.Multiline);
      Dictionary<string, string> found = [];

      foreach (string file in files)
      {
         foreach (Match match in pattern.Matches(File.ReadAllText(file)))
         {
            found.TryAdd(match.Groups[1].Value, file);
         }
      }

      return found;
   }

   private static IEnumerable<string> script_natives(VmManifest manifest, List<string> files)
   {
      HashSet<string> found = [];

      foreach (string text in files.Select(File.ReadAllText))
      {
         found.UnionWith(ids().Matches(text).Select(match => match.Value));
         found.UnionWith(words().Matches(text).Select(match => match.Groups[1].Value));
      }

      foreach (VmOp op in manifest.ops.Values)
      {
         bool is_named = found.Contains(op.symbol) || found.Contains(ID_PREFIX + op.symbol.ToUpperInvariant());
         string called = $"{manifest.file}: native {op.name} ({op.id})";

         if (op.implemented && !is_named)
         {
            yield return $"{called} is marked implemented, but no source refers to it";
         }
         else if (is_named && !op.implemented)
         {
            yield return $"{called} is referenced in the sources, but marked not implemented";
         }
      }
   }

   [GeneratedRegex($@"\b{ID_PREFIX}\w+")]
   private static partial Regex ids();

   [GeneratedRegex("\"(\\w+)\"")]
   private static partial Regex words();
}
