using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Games;

/// <summary>Where a template was found.</summary>
internal enum TemplateOrigin
{
   /// <summary>It is part of this program.</summary>
   BuiltIn,

   /// <summary>A sample of the engine.</summary>
   Engine,

   /// <summary>The reference repository.</summary>
   Reference,

   /// <summary>A plugin of the game.</summary>
   Plugin,
}

/// <summary>Battle data a new game can start from: a folder with a template.json.</summary>
/// <param name="id">Its id, unique among the templates found.</param>
/// <param name="name">Its name for the user.</param>
/// <param name="description">What it gives.</param>
/// <param name="version">Its version.</param>
/// <param name="folder">Its folder; for a built-in one the name of its folder in the program.</param>
/// <param name="origin">Where it was found.</param>
/// <param name="parts">The files of each part, in the order of <see cref="PARTS"/>.</param>
/// <param name="plugin">The plugin that has it, or null.</param>
internal sealed record GameTemplate(string id, string name, string description, long version, string folder,
                                    TemplateOrigin origin, OrderedDictionary<string, IReadOnlyList<string>> parts,
                                    string? plugin)
{
   /// <summary>A template's manifest schema.</summary>
   public const string SCHEMA = "capsule.template/1";

   /// <summary>The name of a template's manifest.</summary>
   public const string FILE = "template.json";

   /// <summary>The parts a template may give.</summary>
   public static readonly IReadOnlyList<string> PARTS = ["structure", "logic", "content"];

   private static readonly IReadOnlyList<string> keys =
      ["schema", "id", "name", "description", "version", "editor", "parts"];

   /// <summary>Where it was found, for the user.</summary>
   public string origin_text => origin switch
   {
      TemplateOrigin.BuiltIn => "built in",
      TemplateOrigin.Engine => "engine sample",
      TemplateOrigin.Reference => "reference repo",
      _ => "plugin",
   };

   /// <summary>Its line in a list.</summary>
   public string label => $"{name} ({origin_text}{(plugin is null ? "" : $" {plugin}")}, version {version})";

   /// <summary>The files of some parts, or of all.</summary>
   /// <exception cref="DocumentError">It has no such part.</exception>
   public List<string> files(IReadOnlyList<string>? wanted = null)
   {
      List<string> unknown = wanted?.Where(part => !parts.ContainsKey(part)).ToList() ?? [];
      return unknown.Count == 0
         ? parts.Where(part => wanted?.Contains(part.Key) != false).SelectMany(part => part.Value).ToList()
         : throw new DocumentError($"template {id} has no part {string.Join(", ", unknown)} (parts: " +
                                   $"{string.Join(", ", parts.Keys)})");
   }

   /// <summary>The content of one of its files.</summary>
   public byte[] read(string file)
   {
      return origin == TemplateOrigin.BuiltIn
         ? BuiltInFiles.read($"{folder}/{file}")
         : File.ReadAllBytes(Path.Combine(folder, file));
   }

   /// <summary>Loads a template.</summary>
   /// <param name="path">Its folder or its manifest.</param>
   /// <param name="origin">Where it was found.</param>
   /// <param name="plugin">The plugin that has it, or null.</param>
   /// <exception cref="DocumentError">It is no template.</exception>
   public static GameTemplate load(string path, TemplateOrigin origin, string? plugin = null)
   {
      string file = Directory.Exists(path) ? Path.Combine(path, FILE) : path;
      string folder = Path.GetDirectoryName(Path.GetFullPath(file))!;
      return of(PlainPath.read(file), file, PathText.real(folder), origin, plugin,
                name => File.Exists(Path.Combine(folder, name)));
   }

   /// <summary>Loads a template that is part of this program.</summary>
   public static GameTemplate load_built_in(string folder)
   {
      return of(JsonText.parse(BuiltInFiles.text($"{folder}/{FILE}")), FILE, folder, TemplateOrigin.BuiltIn, null,
                name => BuiltInFiles.exists($"{folder}/{name}"));
   }

   private static GameTemplate of(object? value, string where, string folder, TemplateOrigin origin, string? plugin,
                                  Func<string, bool> exists)
   {
      ManifestCheck check = ManifestCheck.of(value, where, SCHEMA, "template", keys);
      string id = check.id();
      string name = check.name();
      string description = check.data.get("description", "") as string ??
                           throw new DocumentError($"{where}: description is a text");
      long version = check.version();

      if (check.data.child("parts") is not { Count: > 0 } given)
      {
         throw new DocumentError($"{where}: parts maps {string.Join(", ", PARTS)} to lists of files");
      }

      List<string> unknown = given.Keys.Where(key => !PARTS.Contains(key)).Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError($"{where}: unknown part(s) {string.Join(", ", unknown)} (parts: " +
                                 $"{string.Join(", ", PARTS)})");
      }

      OrderedDictionary<string, IReadOnlyList<string>> parts = [];
      HashSet<string> seen = [];

      foreach (string part in PARTS.Where(given.ContainsKey))
      {
         if (given.array(part) is not { Count: > 0 } listed)
         {
            throw new DocumentError($"{where}: parts.{part} lists at least one file");
         }

         List<string> files = [];

         foreach (object? entry in listed)
         {
            string file = relative(entry, $"{where}: parts.{part}");

            if (!seen.Add(file))
            {
               throw new DocumentError($"{where}: {file} is listed twice");
            }

            files.Add(exists(file) ? file : throw new DocumentError(
               $"{where}: parts.{part} names {file}, which is not in {Path.GetDirectoryName(where)}"));
         }

         parts[part] = files;
      }

      return new GameTemplate(id, name, description, version, folder, origin, parts, plugin);
   }

   private static string relative(object? value, string where)
   {
      if (value is not string { Length: > 0 } path || path.Contains('\\'))
      {
         throw new DocumentError($"{where}: a file is a relative path written with \"/\" (got " +
                                 $"{JsonText.repr(value)})");
      }

      return !PlainPath.is_absolute(path) && !PlainPath.goes_up(path) && PlainPath.is_shortest(path) ? path
         : throw new DocumentError($"{where}: {JsonText.repr(path)} must be a plain relative path inside the " +
                                   "template folder");
   }
}
