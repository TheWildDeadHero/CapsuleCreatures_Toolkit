using System.Text.Json;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Games;

/// <summary>A JSON file opened to look at.</summary>
/// <param name="path">The file.</param>
/// <param name="data">What it holds.</param>
/// <param name="size">Its size in bytes.</param>
internal sealed record JsonFile(string path, object? data, long size)
{
   private const int SHOWN_CHARACTERS = 80;
   private const int GROUP_SIZE = 200;

   /// <summary>What the file is, in a line.</summary>
   public string banner
   {
      get
      {
         string? schema = (data as JsonObject)?.text("schema");
         string what = string.IsNullOrEmpty(schema) ? "no schema" : $"schema {schema}";
         string owner = schema is not null && EmptyDocuments.knows(schema)
            ? "a studio editor opens it for editing"
            : "no studio editor: importer / game data, shown read-only";
         return $"{Path.GetFileName(path)} ({size} bytes, {what}): read-only here; {owner}";
      }
   }

   /// <summary>Whether a file can be read and is of another kind than wanted.</summary>
   /// <param name="path">The file.</param>
   /// <param name="wanted">The schema wanted.</param>
   public static bool is_other(string path, string wanted)
   {
      try
      {
         return (open(path).data as JsonObject)?.text("schema") != wanted;
      }
      catch (DocumentError)
      {
         return false;
      }
   }

   /// <summary>Opens a file.</summary>
   /// <exception cref="DocumentError">It cannot be read, or is no JSON.</exception>
   public static JsonFile open(string path)
   {
      try
      {
         return new JsonFile(PathText.real(path), ManifestFiles.json(path), new FileInfo(path).Length);
      }
      catch (Exception e) when (e is IOException or JsonException)
      {
         throw new DocumentError($"{Path.GetFileName(path)}: {e.Message}");
      }
   }

   /// <summary>A value in a few words: how much a list or object holds, or the value itself.</summary>
   public static string summary(object? value)
   {
      switch (value)
      {
         case JsonGroup group:
            return $"({group.end - group.start} of {count(group.value)})";

         case JsonObject entries:
            return $"{{{entries.Count} keys}}";

         case JsonArray list:
            return $"[{list.Count} items]";

         default:
            string text = JsonText.format_flat(value);
            return text.Length <= SHOWN_CHARACTERS ? text : text[..(SHOWN_CHARACTERS - 1)] + "…";
      }
   }

   /// <summary>Whether a value has something inside.</summary>
   public static bool opens(object? value) => value is JsonGroup || count(value) > 0;

   /// <summary>What is directly inside a value, with its name; a long list or object is split into groups.</summary>
   public static List<(string name, object? value)> inside(object? value)
   {
      if (value is JsonGroup group)
      {
         return entries(group.value, group.start, group.end);
      }

      int total = count(value);

      if (total <= GROUP_SIZE)
      {
         return entries(value, 0, total);
      }

      return Enumerable.Range(0, (total + GROUP_SIZE - 1) / GROUP_SIZE).Select(number =>
      {
         int start = number * GROUP_SIZE;
         int end = Math.Min(start + GROUP_SIZE, total);
         string name = value is JsonArray ? $"[{start}-{end - 1}]" : $"{start}-{end - 1} (keys)";
         return (name, (object?)new JsonGroup(value, start, end));
      }).ToList();
   }

   private static List<(string name, object? value)> entries(object? value, int start, int end)
   {
      return value switch
      {
         JsonArray list => Enumerable.Range(start, end - start).Select(i => ($"[{i}]", list[i])).ToList(),
         JsonObject keys => Enumerable.Range(start, end - start).Select(keys.GetAt)
                                      .Select(entry => (entry.Key, entry.Value)).ToList(),
         _ => [],
      };
   }

   private static int count(object? value)
   {
      return value switch
      {
         JsonArray list => list.Count,
         JsonObject entries => entries.Count,
         _ => 0,
      };
   }

   /// <summary>Some of the entries of a long list or object.</summary>
   private sealed record JsonGroup(object? value, int start, int end);
}
