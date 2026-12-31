using Jade.Core.Assets.Editors;
using Jade.Core.Assets.Tables;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Boxes.Editors;

/// <summary>The texts and fonts a style's preview can show: those of the manifest's tables.</summary>
/// <param name="session">The open manifest.</param>
internal sealed class StyleTexts(AssetSession session)
{
   private const string TEXT_PREFIX = "text:";

   /// <summary>The tables, with translations.</summary>
   public List<TableRef> tables { get; } = AssetTables.table_set(session.manifest);

   /// <summary>A table's name for a choice.</summary>
   public static string name_of(TableRef table)
   {
      return table.language.Length > 0 ? $"{table.label} [{table.language}]" : table.label;
   }

   /// <summary>The keys of a table's texts, or none when it cannot be read.</summary>
   public IEnumerable<string> keys(string? path) => path is null ? [] : texts_of(path)?.Keys ??
      Enumerable.Empty<string>();

   /// <summary>The text behind a key, or null when no table has it.</summary>
   /// <param name="key">The key.</param>
   /// <param name="is_first">Says which tables are asked first: another language may have the key too.</param>
   public string? find(string key, Func<TableRef, bool> is_first)
   {
      foreach (TableRef table in tables.OrderBy(t => !is_first(t)))
      {
         if (texts_of(table.path) is JsonObject texts && texts.TryGetValue(key, out object? found))
         {
            return found is JsonObject entry ? entry.text("text") ?? "" : PythonValues.text_of(found);
         }
      }

      return null;
   }

   /// <summary>The codes of a menu's option: a text, or text:KEY for one of the tables.</summary>
   public List<int> option(string line)
   {
      string? found = null;

      if (line.StartsWith(TEXT_PREFIX, StringComparison.Ordinal))
      {
         string table = line[TEXT_PREFIX.Length..].Split('.')[0];
         found = find(line, t => Path.GetFileNameWithoutExtension(t.path) == table);
      }

      return session.text.encode(found ?? line, "menu option");
   }

   /// <summary>A compiled font of the manifest, or null when there is none with that key.</summary>
   /// <param name="key">The font's key.</param>
   /// <param name="problem">Why it does not compile, or null.</param>
   public CompiledFont? font(string? key, out string? problem)
   {
      problem = null;

      if (session.fonts().Where(f => f.label == key).Select(f => f.path).FirstOrDefault() is not string path)
      {
         return null;
      }

      try
      {
         return session.text.font(path);
      }
      catch (DocumentError e)
      {
         problem = e.Message;
         return null;
      }
   }

   private JsonObject? texts_of(string path)
   {
      try
      {
         return session.table(path).data.child("texts");
      }
      catch (DocumentError)
      {
         return null;
      }
   }
}
