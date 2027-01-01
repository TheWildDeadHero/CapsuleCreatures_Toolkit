using System.Runtime.CompilerServices;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Audio;

/// <summary>The entries of an audio manifest: finding, checking and removing them, and the files they name.</summary>
public static class AudioEntries
{
   private const int SHOWN_USERS = 4;
   private static readonly string[] sections_with_files = ["samples", "songs"];
   private static readonly string[] file_fields = ["data", "asm", "midi"];
   private static readonly string[] voice_references = ["sample", "wave", "instruments", "keymap"];
   private static readonly ConditionalWeakTable<Document, Checked> checks = [];

   private sealed record Checked(int revision, IReadOnlyList<string> problems);

   /// <summary>What is wrong with the manifest as it is now.</summary>
   public static IReadOnlyList<string> validate(Document document)
   {
      return AudioManifest.check(document.data, document.folder, document.pending_files).problems;
   }

   /// <summary>What is wrong with the manifest; it is checked again only after a change.</summary>
   public static IReadOnlyList<string> problems(Document document)
   {
      if (checks.TryGetValue(document, out Checked? last) && last.revision == document.revision)
      {
         return last.problems;
      }

      IReadOnlyList<string> found = validate(document);
      checks.AddOrUpdate(document, new Checked(document.revision, found));
      return found;
   }

   /// <summary>Makes a change that may not bring a new problem.</summary>
   /// <param name="document">The manifest.</param>
   /// <param name="label">The undo step's name.</param>
   /// <param name="change">Changes the manifest it gets.</param>
   /// <exception cref="DocumentError">It would; nothing changed.</exception>
   public static void edit(Document document, string label, Action<JsonObject> change)
   {
      HashSet<string> before = [.. problems(document)];
      IReadOnlyList<string> after = [];
      document.edit(label, () =>
      {
         change(document.data);
         after = validate(document);
         List<string> added = [.. after.Where(p => !before.Contains(p))];

         if (added.Count > 0)
         {
            throw new DocumentError($"{label}: {string.Join("; ", added)}");
         }
      });
      checks.AddOrUpdate(document, new Checked(document.revision, after));
   }

   /// <summary>The entries of a section.</summary>
   public static IEnumerable<JsonObject> entries(Document document, string section)
   {
      return (document.data.array(section) ?? []).objects();
   }

   /// <summary>The keys of a kind, in the manifest's order.</summary>
   public static List<string> keys(Document document, string kind)
   {
      return [.. entries(document, section_of(kind)!).Select(e => e.text("key")).OfType<string>()];
   }

   /// <summary>The section a kind of key is in, or null.</summary>
   public static string? section_of(string kind)
   {
      return AudioRules.SECTIONS.FirstOrDefault(s => s.kind == kind).section;
   }

   /// <summary>An entry.</summary>
   /// <exception cref="DocumentError">There is none.</exception>
   public static JsonObject entry(Document document, string key)
   {
      string section = section_of(key.Split(':')[0]) ?? throw new DocumentError(
         $"{JsonText.repr(key)}: an audio key starts with one of " +
         $"{string.Join(", ", AudioRules.SECTIONS.Select(s => s.kind))}:");
      return entries(document, section).FirstOrDefault(e => e.text("key") == key) ??
             throw new DocumentError($"no {key} in the manifest");
   }

   /// <summary>A name with its kind in front.</summary>
   public static string full_key(string name, string kind)
   {
      return name.StartsWith($"{kind}:", StringComparison.Ordinal) ? name : $"{kind}:{name}";
   }

   /// <summary>The key of a new entry.</summary>
   /// <param name="document">The manifest.</param>
   /// <param name="name">Its name, with or without its kind.</param>
   /// <param name="kind">Its kind.</param>
   /// <exception cref="DocumentError">The name is empty or taken.</exception>
   public static string new_key(Document document, string name, string kind)
   {
      string key = full_key(name, kind);

      if (key.Length == kind.Length + 1)
      {
         throw new DocumentError($"{JsonText.repr(key)}: the key must look like {kind}:NAME");
      }

      return keys(document, kind).Contains(key) ? throw new DocumentError($"{key} already exists") : key;
   }

   /// <summary>Who uses an entry, in words.</summary>
   public static List<string> references(Document document, string key)
   {
      List<string> users = [];

      foreach (string section in (string[])["voice_banks", "instrument_sets"])
      {
         foreach (JsonObject set in entries(document, section))
         {
            users.AddRange(set.text("bank") == key ? [set.text("key")!] : []);
            users.AddRange((set.array("voices") ?? []).Index().Where(v => names(v.Item, key))
                                                      .Select(v => $"{set.text("key")} voice {v.Index}"));
         }
      }

      users.AddRange(entries(document, "songs").Where(s => s.text("instruments") == key).Select(s => s.text("key")!));

      foreach (JsonObject clip in entries(document, "clips"))
      {
         users.AddRange(names(clip.get("voice"), key) ? [clip.text("key")!] : []);
         users.AddRange(clip.text("reverse_of") == key ? [clip.text("key")!] : []);
      }

      users.AddRange((document.data.array("song_table") ?? []).Index()
                        .Where(s => (s.Item as JsonObject)?.text("song") == key).Select(s => $"sound {s.Index}"));
      return users;
   }

   /// <summary>Removes an entry nothing uses.</summary>
   /// <exception cref="DocumentError">Something does.</exception>
   public static void remove(Document document, string key)
   {
      _ = entry(document, key);
      List<string> users = references(document, key);

      if (users.Count > 0)
      {
         throw new DocumentError($"{key} is used by {string.Join(", ", users.Take(SHOWN_USERS))}" +
                                 (users.Count > SHOWN_USERS ? " ..." : ""));
      }

      edit(document, $"Remove {key}",
           data => data.array(section_of(key.Split(':')[0])!)!.Remove(entry(document, key)));
   }

   /// <summary>The bytes of a file the manifest names: the unsaved import, or the file's.</summary>
   /// <exception cref="DocumentError">It can't be read.</exception>
   public static byte[] file_bytes(Document document, string relative)
   {
      if (document.pending_files.TryGetValue(relative, out byte[]? imported))
      {
         return imported;
      }

      string path = Path.Combine(document.folder, relative);

      try
      {
         return File.ReadAllBytes(path);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         throw new DocumentError($"{relative}: {Compilers.FileProblems.reason(e, path)}");
      }
   }

   /// <summary>The files the manifest names, as it names them.</summary>
   public static List<string> files(Document document)
   {
      return [.. sections_with_files.SelectMany(section => entries(document, section))
                                    .SelectMany(entry => file_fields.Select(entry.text).OfType<string>()).Distinct()];
   }

   /// <summary>A path for a new file that nothing uses yet: "folder/stem.suffix", numbered when needed.</summary>
   public static string unique_file(Document document, string folder, string stem, string suffix)
   {
      HashSet<string> used = [.. document.pending_files.Keys, .. files(document)];

      for (int n = 0;; n++)
      {
         string relative = n == 0 ? $"{folder}/{stem}{suffix}" : $"{folder}/{stem}_{n}{suffix}";

         if (!used.Contains(relative) && !Path.Exists(Path.Combine(document.folder, relative)))
         {
            return relative;
         }
      }
   }

   /// <summary>Gives a file new bytes and changes the manifest; when that fails, the file stays as it was.</summary>
   internal static void edit_with_file(Document document, string label, string relative, byte[] bytes,
                                       Action<JsonObject> change)
   {
      byte[]? before = document.pending_files.GetValueOrDefault(relative);
      IReadOnlyList<string> known = problems(document);
      document.pending_files[relative] = bytes;

      try
      {
         checks.AddOrUpdate(document, new Checked(document.revision, known));
         edit(document, label, change);
      }
      catch
      {
         if (before is null)
         {
            document.pending_files.Remove(relative);
         }
         else
         {
            document.pending_files[relative] = before;
         }

         throw;
      }
   }

   private static bool names(object? value, string key)
   {
      return value is JsonObject voice && voice_references.Any(field => voice.text(field) == key);
   }
}
