using Jade.Core.Assets.Editors;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Text;

namespace Jade.Core.Assets.Tables.Editors;

/// <summary>A table's texts in each language, side by side, and what each language lacks.</summary>
internal sealed class TableLanguages
{
   private const string KEY_COLUMN = "Key";
   private const string MISSING = "(missing)";
   private const int KEYS_NAMED = 8;
   private const double KEY_WIDTH = 160;

   private bool only_missing;

   /// <summary>The languages of a table.</summary>
   /// <param name="session">The open manifest.</param>
   /// <param name="tables">Its tables with their translations.</param>
   /// <param name="table">The table shown.</param>
   /// <param name="key">The text shown.</param>
   /// <param name="language">The field of the table's own language.</param>
   /// <param name="changed">Called when what is listed changes.</param>
   /// <param name="choose">Called with the key the user picks.</param>
   public Group view(AssetSession session, List<TableRef> tables, Document table, string? key, Node language,
                     Action changed, Action<string> choose)
   {
      Dictionary<string, Document> documents = documents_of(session, tables, table);
      var matrix = AssetTables.key_matrix(documents);
      List<string> languages = languages_of(documents, table);
      List<string> keys = TextTables.rows(table).Select(row => row.key).ToList();
      string? build = AssetTables.build_language(session.manifest, null, session.tables);
      string? fallback = AssetTables.language_setting(session.manifest, AssetTables.FALLBACK);

      if (only_missing)
      {
         keys = keys.Where(k => !matrix[k].ContainsKey("") && languages.Any(l => !matrix[k].ContainsKey(l))).ToList();
      }

      List<TableColumn> columns =
      [
         new(KEY_COLUMN) { width = KEY_WIDTH },
         .. languages.Select(name => new TableColumn(name == build ? $"{name} (build)" : name)),
      ];
      return new Group("Languages", new Column(
         new Row(language, new Check("Missing only", only_missing, on =>
         {
            only_missing = on;
            changed();
         })),
         new Table(columns, keys.Select(IReadOnlyList<TableCell> (k) =>
                   [
                      k, .. languages.Select(l => cell(documents, matrix[k], k, l, fallback)),
                   ]).ToList())
         {
            key = "languages", weight = 1, selected_row = keys.IndexOf(key ?? ""),
            select = (row, _) => choose(keys[row]),
         },
         new Label(summary(session, documents, languages, build, fallback)) { key = "language_summary" }));
   }

   /// <summary>The tables by their files; only the shown one while there is no second language.</summary>
   private static Dictionary<string, Document> documents_of(AssetSession session, List<TableRef> tables, Document table)
   {
      Dictionary<string, Document> found = [];

      if (tables.Select(t => t.language).Where(language => language.Length > 0).Distinct().Count() > 1)
      {
         foreach (TableRef other in tables)
         {
            try
            {
               found[other.path] = session.table(other.path);
            }
            catch (DocumentError)
            {
               // The Manifest tab names a table that cannot be read.
            }
         }
      }

      if (found.Count == 0)
      {
         found[table.path] = table;
      }

      return found;
   }

   private static List<string> languages_of(Dictionary<string, Document> documents, Document table)
   {
      List<string> found = documents.Values.Select(language_of).Where(language => language.Length > 0).Distinct()
                                    .Order(PythonText.order).ToList();
      return found.Count > 0 ? found : [language_of(table)];
   }

   private static string language_of(Document table) => table.data.text(AssetTables.LANGUAGE) ?? "";

   private static TableCell cell(Dictionary<string, Document> documents, Dictionary<string, string> places, string key,
                                 string language, string? fallback)
   {
      if (places.TryGetValue(language, out string? path) || places.TryGetValue("", out path))
      {
         return text_of(documents, path, key);
      }

      return fallback is not null && fallback != language && places.TryGetValue(fallback, out string? other)
         ? new TableCell($"({fallback}) {text_of(documents, other, key)}") { style = TextStyle.Muted }
         : new TableCell(MISSING) { style = TextStyle.Error };
   }

   private static string text_of(Dictionary<string, Document> documents, string path, string key)
   {
      object? entry = documents.GetValueOrDefault(path)?.data.child("texts")?.get(key);
      return ((entry as JsonObject)?.text("text") ?? entry as string ?? "").Replace("\n", "\\n");
   }

   private static string summary(AssetSession session, Dictionary<string, Document> documents, List<string> languages,
                                 string? build, string? fallback)
   {
      string named = string.Join(", ", languages);
      List<string> lines =
      [
         $"Languages: {(named.Length > 0 ? named : "none")}; a build takes {build ?? "no language"}" +
         (fallback is null ? "" : $", fallback {fallback}"),
      ];

      if (AssetTables.language_problem(session.manifest, null, session.tables) is string problem)
      {
         lines.Add($"error: {problem}");
      }

      foreach ((string language, List<string> missing) in AssetTables.missing_translations(documents))
      {
         int filled = AssetTables.fallback_keys(documents, language, fallback).Count;
         lines.Add($"{language} lacks {missing.Count} keys{(filled > 0 ? $" ({filled} from {fallback})" : "")}: " +
                   string.Join(", ", missing.Take(KEYS_NAMED)) + (missing.Count > KEYS_NAMED ? "..." : ""));
      }

      return string.Join('\n', lines);
   }
}
