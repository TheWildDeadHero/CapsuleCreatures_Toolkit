using System.Text.Json;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Plugins;

/// <summary>What a plugin's connector declares.</summary>
/// <param name="id">The plugin's id.</param>
/// <param name="title">Its name for the user.</param>
/// <param name="points">The attach points and the block that goes on their records.</param>
internal sealed record Connector(string id, string title, OrderedDictionary<string, ConnectorField> points)
{
   /// <summary>Reads what plugin_host.py gives for a connector.</summary>
   public static Connector of(JsonObject described)
   {
      OrderedDictionary<string, ConnectorField> points = [];

      foreach ((string point, object? schema) in described.child("points") ?? [])
      {
         points[point] = new ConnectorField((JsonObject)schema!);
      }

      string id = described.text("id")!;
      return new Connector(id, described.text("title") is { Length: > 0 } title ? title : id, points);
   }
}

/// <summary>A block to give a record, or null to take it away.</summary>
internal sealed record BlockChange(string point, string name, JsonObject? block);

/// <summary>The plugins' data in an open game: the blocks on its records, edited as other changes are.</summary>
/// <param name="project">The game's project manifest.</param>
/// <param name="workspace">The game's documents.</param>
/// <param name="connectors">The plugins with a connector.</param>
/// <param name="owner">Who holds the documents that are opened.</param>
internal sealed class PluginData(Document project, Workspace workspace, IReadOnlyList<Connector> connectors,
                                 object owner)
{
   /// <summary>The battle data's lists and the kind of reference that names their entries.</summary>
   private static readonly Dictionary<string, string> battle_kinds = new()
   {
      ["species"] = "species", ["moves"] = "move", ["items"] = "item", ["parties"] = "party",
      ["presenters"] = "presenter",
   };

   private readonly PluginRecords all_records = new(project, path => read(workspace, path));

   /// <summary>The plugins with a connector.</summary>
   public IReadOnlyList<Connector> connectors { get; } = connectors;

   /// <summary>The records of an attach point; for "cell" the maps.</summary>
   public List<PluginRecord> targets(string point) => all_records.all(point);

   /// <summary>The names a reference of a kind can have.</summary>
   public List<string> names(string kind) => all_records.names(kind);

   /// <summary>A record by its name.</summary>
   /// <exception cref="DocumentError">There is none.</exception>
   public PluginRecord target(string point, string name) => all_records.find(point, name);

   /// <summary>The document a record is in.</summary>
   public Document document(PluginRecord record) => document(record.path);

   /// <summary>Puts what a plugin's own code made of whole files into their documents.</summary>
   /// <param name="changed">The files' new values by path.</param>
   /// <param name="label">What the change is called.</param>
   public void take(JsonObject changed, string label)
   {
      foreach ((string path, object? value) in changed)
      {
         Document file = document(path);
         file.edit(label, () =>
         {
            file.data.Clear();

            foreach ((string key, object? part) in (JsonObject)value!)
            {
               file.data[key] = part;
            }
         });
      }
   }

   /// <summary>The block on a record, or null.</summary>
   public object? get(string plugin, string point, string name)
   {
      PluginRecord record = target(point, name);
      return PluginRecords.get(document(record).data, record, plugin);
   }

   /// <summary>The records that have a plugin's block; cells as MAP@x,y.</summary>
   public List<string> records(string plugin, string point)
   {
      return targets(point).SelectMany(record =>
      {
         JsonObject? file = read(workspace, record.path);
         return file is null ? []
            : point == "cell" ? PluginRecords.cells(file, plugin).Select(cell => $"{record.name}@{cell.x},{cell.y}")
            : PluginRecords.get(file, record, plugin) is null ? [] : (IEnumerable<string>)[record.name];
      }).ToList();
   }

   /// <summary>The block a plugin puts on an attach point's records.</summary>
   /// <exception cref="DocumentError">It puts none there.</exception>
   public ConnectorField schema(string plugin, string point)
   {
      Connector connector = connectors.FirstOrDefault(c => c.id == plugin) ?? throw new DocumentError(
         $"the game has no plugin {JsonText.repr(plugin)} with a connector (it has: " +
         $"{(connectors.Count == 0 ? "none" : string.Join(", ", connectors.Select(c => c.id)))})");
      return connector.points.GetValueOrDefault(point) ?? throw new DocumentError(
         $"{plugin} does not attach at {point} (it attaches at {string.Join(", ", connector.points.Keys)})");
   }

   /// <summary>What is wrong with a block, a line for each problem.</summary>
   public List<string> problems(string plugin, string point, object? block)
   {
      return schema(plugin, point).check(block, $"{point} {plugin}");
   }

   /// <summary>Gives a record a block, or takes it away, as a change that can be undone.</summary>
   public void set(string plugin, BlockChange change)
   {
      schema(plugin, change.point);
      PluginRecord record = target(change.point, change.name);
      Document file = document(record);
      string title = connectors.First(c => c.id == plugin).title;
      file.edit($"{(change.block is null ? "Remove" : "Set")} {title} on {change.point} {change.name}",
                () => PluginRecords.set(file.data, record, plugin, JsonValues.copy(change.block) as JsonObject));
   }

   /// <summary>Makes several changes as one step.</summary>
   /// <returns>How many records changed.</returns>
   public int apply(string plugin, IReadOnlyList<BlockChange> changes, string label)
   {
      List<(PluginRecord record, JsonObject? block)> planned = changes.Select(change =>
      {
         schema(plugin, change.point);
         return (target(change.point, change.name), change.block);
      }).ToList();
      int changed = 0;
      EditGroup.run(label, () =>
      {
         foreach ((PluginRecord record, JsonObject? block) in planned)
         {
            Document file = document(record);

            if (!JsonValues.same(PluginRecords.get(file.data, record, plugin), block))
            {
               file.edit(label, () => PluginRecords.set(file.data, record, plugin,
                                                        JsonValues.copy(block) as JsonObject));
               changed++;
            }
         }
      });
      return changed;
   }

   /// <summary>The changes a plugin's file asks for, checked.</summary>
   /// <param name="plugin">The plugin's id.</param>
   /// <param name="answer">What plugin_host.py read from the file.</param>
   public List<BlockChange> changes_of(string plugin, object? answer)
   {
      List<BlockChange> changes = [];
      List<string> wrong = [];

      foreach (JsonArray change in ((JsonArray)answer!).OfType<JsonArray>())
      {
         (string point, string name) = ((string)change[0]!, (string)change[1]!);
         target(point, name);

         if (change[2] is not null)
         {
            wrong.AddRange(problems(plugin, point, change[2]));
         }

         changes.Add(new BlockChange(point, name, change[2] as JsonObject));
      }

      return wrong.Count == 0 ? changes : throw new DocumentError(string.Join("; ", wrong));
   }

   /// <summary>Follows a rename in the battle data into the blocks that name the entry.</summary>
   /// <param name="list">The battle data's list, such as "moves".</param>
   /// <param name="old">The entry's name.</param>
   /// <param name="name">Its new name, or null to only look it up.</param>
   /// <param name="label">What the change is called.</param>
   /// <returns>Where the name was found.</returns>
   public List<string> follow_battle_rename(string list, string old, string? name, string label)
   {
      return battle_kinds.TryGetValue(list, out string? kind) ? follow_rename(kind, old, name, label) : [];
   }

   /// <summary>Follows a rename into the blocks that name the thing.</summary>
   /// <param name="kind">What was renamed, such as "map" or "move".</param>
   /// <param name="old">Its name.</param>
   /// <param name="name">Its new name, or null to only look it up.</param>
   /// <param name="label">What the change is called.</param>
   /// <returns>Where the name was found.</returns>
   public List<string> follow_rename(string kind, string old, string? name, string label)
   {
      List<string> found = [];

      foreach (Connector connector in connectors)
      {
         foreach ((string point, ConnectorField schema) in connector.points)
         {
            List<IReadOnlyList<string>> paths = schema.references(kind);

            foreach (string holder in paths.Count == 0 ? [] : records(connector.id, point))
            {
               PluginRecord record = target(point, holder);
               Document file = document(record);
               object? block = JsonValues.copy(PluginRecords.get(file.data, record, connector.id));
               List<IReadOnlyList<string>> hits =
                  paths.Where(path => ConnectorField.rename(block, path.ToArray(), old, name) > 0).ToList();
               found.AddRange(hits.Select(path => $"{connector.id} {point} {holder}: {string.Join('.', path)}"));

               if (hits.Count > 0 && name is not null)
               {
                  file.edit(label, () => PluginRecords.set(file.data, record, connector.id, block as JsonObject));
               }
            }
         }
      }

      return found;
   }

   private Document document(string path)
   {
      if (workspace.find(path) is Document open)
      {
         return workspace.adopt(open, owner);
      }

      string? schema = (read(workspace, path) ?? throw new DocumentError($"{path}: cannot read")).text("schema");
      return schema is not null && EmptyDocuments.knows(schema)
         ? workspace.open(path, schema, owner, Document.open_keeping_layout)
         : throw new DocumentError($"{path}: the Studio does not edit {JsonText.repr(schema)} files");
   }

   /// <summary>What a file holds, with unsaved changes; null when it cannot be read.</summary>
   private static JsonObject? read(Workspace workspace, string path)
   {
      if (workspace.find(path) is Document open)
      {
         return open.data;
      }

      try
      {
         return JsonText.load(path);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         return null;
      }
   }
}
