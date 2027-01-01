using System.Text.Json;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages.Projects;
using Jade.Core.Panels;
using Jade.Core.Plugins;

namespace Jade.Core.Pages.Plugins;

/// <summary>The data the game's plugins put on its records: a form for each, checks, previews and files.</summary>
internal sealed class PluginDataPanel(ProjectPage page) : PagePanel
{
   private const string CELL = "cell";
   private const string HAS_BLOCK = "● ";
   private const string NO_BLOCK = "   ";
   private const int CELL_RANGE = 4096;

   private readonly OpenPlugins plugins = page.plugins;
   private string? plugin;
   private string? point;
   private string? map;
   private string? record;
   private string? preview;
   private string? format;
   private int x;
   private int y;
   private Document? read_for;

   /// <summary>What the last answer was asked for; null before the first.</summary>
   private string? asked;

   private bool is_asking;
   private string preview_text = "";
   private List<(string severity, string plugin, string message, string point, string name)> found = [];
   private string? check_problem;

   public override string id => "plugin-data";

   public override string title => "Plugin data";

   public override Document? undo_document
   {
      get
      {
         try
         {
            return plugins.data is PluginData data && point is not null && record is not null
               ? data.document(data.target(point, record))
               : null;
         }
         catch (DocumentError)
         {
            return null;
         }
      }
   }

   public override Node view()
   {
      if (read_for != page.project)
      {
         forget();
         read_for = page.project;
      }

      if (!plugins.is_loaded)
      {
         load();
      }

      if (plugins.data is not PluginData data || data.connectors.Count == 0)
      {
         return new Column(
            new Label(plugins.is_loaded ? "No plugin with a connector is loaded" : "Reading the plugins..."),
            problem_label());
      }

      choose_first(data);
      ConnectorField schema = data.schema(plugin!, point!);
      object? block = record is null ? null : block_of(data);
      look(data, schema, block);
      return new Column(
         problem_label(),
         new Split(true, records_view(data, block) with { weight = 2 },
                   record_view(data, schema, block) with { weight = 3 }, files_view(data) with { weight = 2 })
         {
            weight = 1,
         });
   }

   private Label? problem_label()
   {
      string text = string.Join('\n', plugins.broken_connectors.Prepend(plugins.problem).OfType<string>());
      return text.Length == 0 ? null : new Label(text, TextStyle.Error) { selectable = true };
   }

   private void forget()
   {
      (plugin, point, map, record, preview, format, asked) = (null, null, null, null, null, null, null);
      (preview_text, check_problem, found) = ("", null, []);
   }

   private async void load()
   {
      await plugins.load();
      refresh();
   }

   // -- what is chosen --------------------------------------------------------------------------------------------

   /// <summary>Chooses what is there where nothing is chosen, or what was chosen is gone.</summary>
   private void choose_first(PluginData data)
   {
      Connector connector = data.connectors.FirstOrDefault(c => c.id == plugin) ?? data.connectors[0];
      plugin = connector.id;
      point = point is not null && connector.points.ContainsKey(point) ? point : connector.points.Keys.First();

      if (point == CELL)
      {
         List<string> maps = data.targets(CELL).Select(target => target.name).ToList();
         map = map is not null && maps.Contains(map) ? map
            : shown_map is string shown && maps.Contains(shown) ? shown : maps.FirstOrDefault();
      }

      List<string> names = names_of(data);
      record = record is not null && names.Contains(record) ? record : names.FirstOrDefault();
      List<PluginPreview> previews = previews_of(connector.id);
      preview = previews.Any(p => p.id == preview) ? preview : previews.FirstOrDefault()?.id;
      List<PluginFormat> formats = formats_of(connector.id);
      format = formats.Any(f => f.id == format) ? format : formats.FirstOrDefault()?.id;
   }

   private string? shown_map => page.studio?.pages.OfType<WorldPage>().FirstOrDefault()?.session?.map_name;

   private List<PluginPreview> previews_of(string of) => plugins.added.previews.Where(p => p.plugin == of).ToList();

   private List<PluginFormat> formats_of(string of) => plugins.added.formats.Where(f => f.plugin == of).ToList();

   /// <summary>The records of the attach point. Of cells, those with a block and the one that was typed.</summary>
   private List<string> names_of(PluginData data)
   {
      if (point != CELL)
      {
         return data.targets(point!).Select(target => target.name).ToList();
      }

      string start = $"{map}@";
      List<string> names = data.records(plugin!, CELL).Where(name => name.StartsWith(start, StringComparison.Ordinal))
                               .Order(StringComparer.Ordinal).ToList();

      if (record?.StartsWith(start, StringComparison.Ordinal) == true && !names.Contains(record))
      {
         names.Add(record);
      }

      return names;
   }

   private object? block_of(PluginData data)
   {
      try
      {
         return data.get(plugin!, point!, record!);
      }
      catch (DocumentError e)
      {
         check_problem = e.Message;
         return null;
      }
   }

   private void change(Action set)
   {
      set();
      refresh();
   }

   private Column records_view(PluginData data, object? block)
   {
      HashSet<string> filled = [.. data.records(plugin!, point!)];
      List<string> ids = data.connectors.Select(c => c.id).ToList();
      Connector connector = data.connectors.First(c => c.id == plugin);
      return new Column(
         new Choice("Plugin", data.connectors.Select(c => c.title).ToList(), ids.IndexOf(plugin!),
                    i => change(() => plugin = ids[i]))
         {
            tip = plugin,
         },
         Choice.of("Attach point", connector.points.Keys.ToList(), point, name => change(() => point = name)) with
         {
            tip = "Where the plugin's blocks go" +
                  (PluginRecords.points.TryGetValue(point!, out string? where) ? $": {where}" : ""),
         },
         point == CELL ? cell_row(data) : null,
         new EntryList(names_of(data).Select(name => new ListEntry(
            name, (filled.Contains(name) ? HAS_BLOCK : NO_BLOCK) + name)).ToList(), record,
                       name => change(() => record = name))
         {
            key = "records", weight = 1, tip = $"{HAS_BLOCK.Trim()}: the record has the plugin's block",
         },
         new Row(new Button("Add block", () => attempt(() => add_block(data)))
                 {
                    enabled = record is not null && block is null, tip = "Give the record the plugin's block",
                 },
                 new Button("Remove block", () => attempt(() => data.set(plugin!, new BlockChange(
                                                                            point!, record!, null))))
                 {
                    enabled = block is not null,
                 }));
   }

   private Row cell_row(PluginData data)
   {
      return new Row(
         Choice.of("Map", data.targets(CELL).Select(target => target.name).ToList(), map,
                   name => change(() => map = name)) with { weight = 1 },
         new NumberField("x", x, -CELL_RANGE, CELL_RANGE, value => x = (int)value),
         new NumberField("y", y, -CELL_RANGE, CELL_RANGE, value => y = (int)value),
         new Button("Go", () => change(() => record = $"{map}@{x},{y}"))
         {
            enabled = map is not null, tip = "Show this cell's block (the list shows the cells that have one)",
         });
   }

   // -- the record -----------------------------------------------------------------------------------------------

   private void add_block(PluginData data)
   {
      data.set(plugin!, new BlockChange(point!, record!, data.schema(plugin!, point!).start()));
   }

   private Column record_view(PluginData data, ConnectorField schema, object? block)
   {
      string heading = record is null ? "Choose a record" : $"{point} {record}";
      (string plugin_id, string point_name, string? name) = (plugin!, point!, record);
      List<Label> problems = block is null || name is null ? [] : problems_of(schema, block);
      return new Column(
      [
         new Label(heading, TextStyle.Heading),
         block is null && record is not null ? new Label("has no block yet", TextStyle.Muted) : null,
         new Scroll(new Group("Fields", RecordFields.view(
            schema, schema.complete(block as JsonObject ?? schema.start()), block is JsonObject,
            data.names, (key, value) => attempt(() => set_field(data, plugin_id, point_name, name!, key, value)))))
         {
            key = $"{plugin}/{point}", weight = 1,
         },
         .. problems,
      ]);
   }

   private void set_field(PluginData data, string of, string at, string name, string key, Func<object?> value)
   {
      JsonObject block = data.get(of, at, name) as JsonObject ??
                         throw new DocumentError("Set field: choose a record with a block (Add block first)");
      object? wanted;

      try
      {
         wanted = value();
      }
      catch (JsonException e)
      {
         throw new DocumentError($"{key}: not JSON ({e.Message})");
      }

      if (block.ContainsKey(key) && JsonValues.same(block[key], wanted))
      {
         return;
      }

      JsonObject changed = JsonValues.copy_object(block);
      changed[key] = wanted;
      data.set(of, new BlockChange(at, name, changed));
   }

   private List<Label> problems_of(ConnectorField schema, object block)
   {
      List<string> own = schema.check(block, $"{point} {plugin}");
      List<(string severity, string message)> lines =
      [
         .. own.Select(message => ("error", message)),
         .. own.Count > 0 ? [] : found.Where(p => p.plugin == plugin && p.point == point && p.name == record)
                                      .Select(p => (p.severity, p.message)),
         .. own.Count > 0 || check_problem is null ? [] : new[] { ("error", check_problem) },
      ];
      return lines.Count == 0 ? [new Label(is_asking ? "Checking..." : "No problems", TextStyle.Muted)]
         : lines.Select(line => new Label($"{line.severity}: {line.message}",
                                          line.severity == "error" ? TextStyle.Error : TextStyle.Warning)
         {
            selectable = true,
         }).ToList();
   }

   // -- what the plugins say ---------------------------------------------------------------------------------------

   /// <summary>Asks the plugins' code for the checks and the preview when something they depend on changed.</summary>
   private async void look(PluginData data, ConnectorField schema, object? block)
   {
      PluginPreview? shown = plugins.added.previews.FirstOrDefault(p => p.id == preview);
      string versions = string.Join(' ', page.workspace.documents.Select(d => $"{d.path}:{d.revision}"));
      string wanted = string.Join('\n', plugin, point, record, preview, versions);

      if (is_asking || asked == wanted)
      {
         return;
      }

      asked = wanted;
      is_asking = true;
      Document? asked_for = page.project;
      List<PluginCall> calls = [new PluginCall("check", [])];

      if (shown is not null && record is not null && (shown.points.Count == 0 || shown.points.Contains(point!)))
      {
         calls.Add(new PluginCall("preview", new JsonObject
         {
            ["preview"] = shown.id, ["attach"] = point, ["name"] = record,
            ["block"] = schema.complete(block as JsonObject ?? schema.start()),
         }));
      }

      try
      {
         PluginRequest question = plugins.request(calls);
         List<PluginAnswer> answers = await host.background(question.run);

         if (asked_for == page.project && data == plugins.data)
         {
            take(answers, shown);
         }
      }
      catch (DocumentError e)
      {
         check_problem = e.Message;
      }
      finally
      {
         is_asking = false;
      }

      refresh();
   }

   private void take(List<PluginAnswer> answers, PluginPreview? shown)
   {
      check_problem = answers[0].error;
      found = (answers[0].result as JsonArray)?.OfType<JsonArray>().Select(
         p => ((string)p[0]!, (string)p[1]!, (string)p[2]!, (string)p[3]!, (string)p[4]!)).ToList() ?? [];
      preview_text = shown is null || record is null ? ""
         : answers.Count == 1 ? $"{shown.title} does not show {point} records"
         : answers[1].result as string ?? $"the preview failed: {answers[1].error}";
   }

   // -- previews and files -----------------------------------------------------------------------------------------

   private Column files_view(PluginData data)
   {
      List<PluginPreview> previews = previews_of(plugin!);
      List<PluginFormat> formats = formats_of(plugin!);
      PluginFormat? chosen = formats.FirstOrDefault(f => f.id == format);
      return new Column(
         new Group("Preview", new Column(
                      previews.Count == 0 ? null
                         : new Choice(null, previews.Select(p => p.title).ToList(),
                                      previews.FindIndex(p => p.id == preview),
                                      i => change(() => preview = previews[i].id)) { key = "preview" },
                      new Label(previews.Count == 0 ? "The plugin has no preview" : preview_text)
                      {
                         key = "preview_text", selectable = true,
                      })) { weight = 1 },
         new Group("Files", new Column(
                      formats.Count == 0 ? new Label("The plugin has no file format", TextStyle.Muted)
                         : new Choice(null, formats.Select(f => $"{f.title} (*{f.suffix})").ToList(),
                                      formats.FindIndex(f => f.id == format),
                                      i => change(() => format = formats[i].id)) { key = "format" },
                      new Row(new Button("Import...", () => attempt(() => import_file(data, chosen!)))
                              {
                                 enabled = chosen?.can_import == true,
                                 tip = "Read a file into the plugin's blocks (one undo step)",
                              },
                              new Button("Export...", () => attempt(() => export_file(chosen!)))
                              {
                                 enabled = chosen?.can_export == true, tip = "Write the plugin's blocks to a file",
                              }))));
   }

   private async Task export_file(PluginFormat to)
   {
      if (await host.save_file(new FileQuestion("Export", to.suffix)) is not string path)
      {
         return;
      }

      PluginRequest question = plugins.request(new PluginCall("export", new JsonObject { ["format"] = to.id }));
      PluginAnswer answer = (await host.background(question.run))[0];

      if (answer.result is string text)
      {
         File.WriteAllText(path, text);
         say($"Exported {Path.GetFileName(path)}");
      }
      else
      {
         await host.tell("Export", answer.error ?? "the format gave no text");
      }
   }

   private async Task import_file(PluginData data, PluginFormat from)
   {
      if (await host.open_file(new FileQuestion("Import", from.suffix)) is not string path)
      {
         return;
      }

      try
      {
         PluginRequest question = plugins.request(new PluginCall("read", new JsonObject
         {
            ["format"] = from.id, ["text"] = File.ReadAllText(path),
         }));
         PluginAnswer answer = (await host.background(question.run))[0];
         string file = Path.GetFileName(path);
         int changed = data.apply(from.plugin, data.changes_of(from.plugin, answer.required), $"Import {file}");
         say($"Imported {file}: {changed} record(s) changed");
      }
      catch (DocumentError e)
      {
         await host.tell("Import", e.Message);
      }
   }
}
