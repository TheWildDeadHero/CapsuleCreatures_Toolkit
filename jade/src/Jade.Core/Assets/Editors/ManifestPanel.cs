using Jade.Core.Assets.Tables;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Editors;

/// <summary>What the manifest reads besides its own assets: included manifests, text tables and languages.</summary>
public sealed class ManifestPanel(AssetsPage page) : AssetPanel(page)
{
   private const int MISSING_SHOWN = 5;
   private const string NOT_SET = "(not set)";

   private static readonly (string key, string heading, string added)[] lists =
      [(AssetTables.INCLUDES, "Includes (asset manifests)", "Add include"),
       (AssetTables.TABLES, "Text tables", "Add text table")];

   private readonly Dictionary<string, string?> chosen = [];
   private string result = "Check runs the engine's asset compiler over the whole manifest.";
   private bool is_refused;

   /// <inheritdoc/>
   public override string id => "manifest";

   /// <inheritdoc/>
   public override string title => "Manifest";

   /// <inheritdoc/>
   protected override Node content()
   {
      return new Split(true, [.. lists.Select(l => list_view(l.key, l.heading, l.added)), side()]);
   }

   private Group list_view(string key, string heading, string added)
   {
      List<string> entries = AssetTables.entries(manifest, key);
      string? selected = chosen.GetValueOrDefault(key) is string kept && entries.Contains(kept) ? kept : null;
      void change(string label, Action<string> edits)
      {
         if (selected is not null)
         {
            edit(label, () => edits(selected));
         }
      }

      return new Group(heading, new Column(
         new EntryList(entries.Select(path => new ListEntry(path, path)).ToList(), selected, path =>
         {
            chosen[key] = path;
            refresh();
         }) { key = key, weight = 1 },
         new Row(
            new Button("Add...", () => attempt(() => add(key, added))) { key = $"add {key}" },
            new Button("Remove", () => change("Remove", path => AssetTables.remove_entry(manifest, key, path)))
            {
               key = $"remove {key}",
            },
            new Button("Up", () => change("Move", path => AssetTables.move_entry(manifest, key, path, -1)))
            {
               key = $"up {key}",
            },
            new Button("Down", () => change("Move", path => AssetTables.move_entry(manifest, key, path, 1)))
            {
               key = $"down {key}",
            }) { wraps = true }) { weight = 1 }) { weight = 1 };
   }

   private Column side()
   {
      return new Column(
         new Group("Languages", languages_view()),
         new Label(reached()) { key = "reached" },
         new Button("Check", check)
         {
            tip = "Compile the whole manifest with the engine (tables, fonts, includes) and fit its authored texts",
         },
         new Label(result, style_of(is_refused)) { key = "result" }) { weight = 1 };
   }

   private Column languages_view()
   {
      List<string> known = AssetTables.languages(manifest, session.tables);
      string? problem = AssetTables.language_problem(manifest, null, session.tables);
      string? build = AssetTables.build_language(manifest, null, session.tables);
      return new Column(
         language_choice(AssetTables.LANGUAGE, "Build language", known,
                         "The language a build takes (the asset compiler's --language wins); a key it lacks takes the " +
                         "fallback's text"),
         language_choice(AssetTables.FALLBACK, "Fallback language", known,
                         "A key the build language lacks takes this language's text"),
         new Label(problem is not null ? $"error: {problem}"
                      : build is not null ? $"A build takes {build}." : "The tables name no language.",
                   style_of(problem is not null)) { key = "language verdict" });
   }

   private Choice language_choice(string key, string label, List<string> known, string tip)
   {
      string? set = AssetTables.language_setting(manifest, key);
      return Choice.of(label, [NOT_SET, .. known], set ?? NOT_SET, name =>
      {
         string? value = name == NOT_SET ? null : name;

         if (value != set)
         {
            edit(label, () => AssetTables.set_language(manifest, key, value, session.tables));
         }
      }) with { enabled = known.Count > 0, tip = tip };
   }

   /// <summary>The tables the manifest reaches, and the texts each language lacks.</summary>
   private string reached()
   {
      List<TableRef> tables = AssetTables.table_set(manifest);
      List<IGrouping<string, TableRef>> languages = tables.GroupBy(t => t.language).ToList();
      int listed = tables.Count(t => t.is_listed);
      string counts = string.Join(", ", languages.Select(l => $"{l.Count()} {(l.Key.Length > 0 ? l.Key : "?")}"));
      string text = $"{listed} tables listed, {tables.Count - listed} translations beside them: " +
                    (counts.Length > 0 ? counts : "none");

      if (languages.Count < 1 + 1)
      {
         return text;
      }

      try
      {
         Dictionary<string, Document> open = tables.DistinctBy(t => t.path).ToDictionary(t => t.path,
                                                                                        t => session.table(t.path));
         string? fallback = AssetTables.language_setting(manifest, AssetTables.FALLBACK);

         foreach ((string language, List<string> keys) in AssetTables.missing_translations(open))
         {
            int filled = AssetTables.fallback_keys(open, language, fallback).Count;
            string note = filled > 0 ? $" ({filled} from the fallback {fallback})" : "";
            text += $"\n{language} lacks {keys.Count} keys{note}, e.g. {string.Join(", ", keys.Take(MISSING_SHOWN))}";
         }
      }
      catch (DocumentError e)
      {
         text += $"\n{e.Message}";
      }

      return text;
   }

   private async Task add(string key, string label)
   {
      if (await host.open_file(new FileQuestion("Add", ".json") { folder = manifest.folder }) is string path)
      {
         edit(label, () => AssetTables.add_entry(manifest, key, path));
      }
   }

   private void check()
   {
      try
      {
         (FitReport fit, int assets) = AssetTables.fit_report(manifest, session.text.page, session.text.field);
         is_refused = false;
         result = $"Compiles: {assets} assets; {fit.is_checked} authored texts checked against their box: {fit.over} " +
                  $"lines wider ({fit.with_placeholders} lines with placeholders measured without them).";
      }
      catch (DocumentError e)
      {
         is_refused = true;
         result = $"Does not compile: {e.Message}";
      }

      refresh();
   }
}
