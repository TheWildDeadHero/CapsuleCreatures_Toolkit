using Jade.Core.Assets.Extensions;
using Jade.Core.Compilers.Extensions;
using Jade.Core.Documents;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Extensions.Editors;

using Fields = Jade.Core.Pages.Battles.Fields;

/// <summary>A game's own commands of the engine's virtual machines, as its build reads them.</summary>
internal sealed class VmExtPanel : PagePanel
{
   private const string EVERY = "(every table)";
   private const string NONE = "-";
   private const double SIDE = 300;

   private static readonly TableColumn[] columns =
      ((string[])["Table", "Id", "Name", "Kind", "Owner", "Waits", "Bytes", "GBA bytes", "Uses", "Implemented",
                  "Milestone"]).Select(title => new TableColumn(title)).ToArray();

   private List<string> manifests = [];
   private List<string> usage = [];
   private string? sizes;
   private string? table;
   private string kind = VmExtensions.filters.Keys.First();
   private string search = "";
   private int row;

   /// <inheritdoc/>
   public override string id => "vm_ext";

   /// <inheritdoc/>
   public override string title => "VM extensions";

   /// <summary>What was read, or null.</summary>
   public VmExtensions? extensions { get; private set; }

   /// <inheritdoc/>
   public override Node view()
   {
      return new Split(true, files(), ops(), details()) { weight = 1 };
   }

   /// <summary>Reads manifests with what belongs to them.</summary>
   /// <returns>Whether they could be read; the status bar says why not.</returns>
   public bool load(List<string> new_manifests, List<string> new_usage, string? new_sizes)
   {
      try
      {
         extensions = VmExtensions.load(new_manifests, new_usage, new_sizes);
      }
      catch (DocumentError error)
      {
         say($"Extensions: {error.Message}");
         return false;
      }

      (manifests, usage, sizes, table, row) = (new_manifests, new_usage, new_sizes, null, 0);
      refresh();
      say($"Extensions: {extensions.rows.Count} ops in {manifests.Count} manifests");
      return true;
   }

   /// <summary>Reads a game's script natives from its folders.</summary>
   public bool open_game(IReadOnlyList<string> folders)
   {
      (List<string> found, List<string> uses) = VmExtensions.of_game(folders);

      if (found.Count > 1)
      {
         return load(found, uses, null);
      }

      say($"Open game: no {VmExtensions.NATIVES_FILE} under {string.Join(", ", folders)}");
      return false;
   }

   private Column files()
   {
      List<string> shown = [.. manifests.Select(path => $"manifest: {Path.GetFileName(path)}"),
                            .. usage.Select(path => $"usage: {Path.GetFileName(path)}"),
                            .. sizes is null ? [] : (string[])[$"sizes: {Path.GetFileName(sizes)}"]];
      bool is_open = extensions is not null;
      return new Column(
         new Button("Open manifests...", () => attempt(open_manifests))
         { tip = "Read capsule.vm-ext/1 manifests (one game's)" },
         new Button("Sample", () => attempt(() => load([VmExtensions.sample()], [], null)))
         { tip = "The engine sandbox's manifest (simple shapes)" },
         new Button("Script sample", () => attempt(() =>
         {
            (List<string> found, List<string> uses) = VmExtensions.script_sample();
            load(found, uses, null);
         })) { tip = "The engine's field script VM with its natives sample (simple shapes)" },
         new Button("Open game...", () => attempt(open_folders))
         { tip = "A game's script natives: its import's content folder, then its build folder" },
         new Button("Add usage...", () => attempt(add_usage))
         { tip = "The banks' usage records (capsule.vm-usage/1)", enabled = is_open },
         new Button("Add GBA sizes...", () => attempt(add_sizes))
         { tip = "An nm -S -C listing of a GBA build", enabled = is_open },
         new EntryList(shown.Select(text => new ListEntry(text, text)).ToList(), null, _ => { }) { key = "files",
                                                                                                  weight = 1 },
         Fields.table(["Table", "Ops", "Generic", "Aliases", "Natives", "Proven", "Unused"],
                      (extensions?.summary() ?? []).Select(IReadOnlyList<string> (one) =>
                         [one.table, $"{one.ops}", $"{one.generic}", $"{one.aliases} ({one.alias_percent}%)",
                          $"{one.natives}", $"{one.proven}", one.unused is int unused ? $"{unused}" : NONE]))
            with { key = "summary", weight = 1 },
         Fields.table(["Natives by class", "Natives", "Uses"],
                      (extensions?.native_classes() ?? []).Select(IReadOnlyList<string> (one) =>
                         [one.label, $"{one.natives}", $"{one.uses}"])) with { key = "classes",
                                                                              weight = 1 }) { width = SIDE };
   }

   private List<VmRow> shown_rows() => extensions?.filtered(table, VmExtensions.filters[kind], search) ?? [];

   private Column ops()
   {
      List<VmRow> rows = shown_rows();
      return new Column(
         new Row(
            Fields.optional_choice(null, extensions?.tables ?? [], table, name => pick(() => table = name), EVERY)
               with { key = "table" },
            Fields.choice(null, VmExtensions.filters.Keys, kind, name => pick(() => kind = name)) with { key = "kind" },
            new TextField(null, search, text => pick(() => search = text))
            { key = "search", placeholder = "Name or reason", live = true, weight = 1 }),
         new Table(columns, rows.Select(cells).ToList())
         {
            key = "ops", weight = 1, selected_row = rows.Count > 0 ? Math.Min(row, rows.Count - 1) : -1,
            select = (index, _) =>
            {
               row = index;
               refresh();
            },
         }) { weight = 2 };
   }

   private void pick(Action change)
   {
      change();
      row = 0;
      refresh();
   }

   private static TableCell[] cells(VmRow one)
   {
      return
      [
         one.manifest.key, VmManifestReader.shown(one.op.id), one.op.name, one.op.kind, one.op.owner,
         one.op.waits ? "yes" : "", one.op.size is int size ? $"{size}" : NONE,
         one.bytes is long bytes ? $"{bytes}" : one.owner_bytes is long all ? $"{all} (owner)" : NONE,
         one.uses is long uses ? $"{uses}" : NONE,
         one.implemented is bool has ? has ? "yes" : "no" : NONE, one.milestone,
      ];
   }

   private Column details()
   {
      List<string> checks = extensions is null ? []
         : [.. extensions.errors.Select(text => $"error: {text}"),
            .. extensions.warnings.Select(text => $"warning: {text}")];
      string shown = extensions is null ? "" : checks.Count > 0 ? string.Join('\n', checks)
         : "Checks: no errors, no warnings.";
      return new Column(
         new Scroll(new Label(shown_rows().ElementAtOrDefault(row) is VmRow one ? string.Join('\n', lines(one)) : "")
         { key = "op", selectable = true }) { weight = 1 },
         new Scroll(new Label(shown) { key = "checks", selectable = true }) { weight = 1 },
         new Button("Copy report", () =>
         {
            host.copy_text(extensions!.report());
            say("Extensions: the natives' report is on the clipboard");
         })
         { enabled = extensions is not null, tip = "The natives with their reasons, owners and sizes" }) { width =
                                                                                                          SIDE };
   }

   /// <summary>What a command is, a line each.</summary>
   public static List<string> lines(VmRow one)
   {
      VmOp op = one.op;
      List<string> steps = op.steps.Select(step => $"   {VmSteps.text_of(step)}").ToList();
      List<string> made =
      [
         $"{op.name} ({VmManifestReader.shown(op.id)}) in {one.manifest.key} — {op.kind}, {one.manifest.name}",
         $"Owner {(op.owner.Length > 0 ? op.owner : NONE)}, tier {op.tier}{(op.waits ? ", may wait" : "")}",
         $"Operands: {Fields.listed(op.operands.Select(part => $"{part.name}: {part.type}").ToList())}",
      ];
      made.AddRange(op.kind != "native" ? ["Steps:", .. steps]
         : [.. native_lines(one), .. steps.Count > 0 ? [$"Alias candidate ({op.parity}):", .. steps] : (string[])[]]);
      made.AddRange(op.glitch.Count > 0 ? [$"Glitch hooks: {string.Join(", ", op.glitch)}"] : []);
      return made;
   }

   private static IEnumerable<string> native_lines(VmRow one)
   {
      yield return $"Native: {one.op.symbol}";
      yield return $"Reason: {one.op.reason}";

      if (one.implemented is bool has)
      {
         yield return $"Implemented by the game: {(has ? "yes" : "no (its generic stand-in)")}";
         yield return $"Milestone: {(one.milestone.Length > 0 ? one.milestone : NONE)}, " +
                      $"class: {VmExtensions.class_of(one.op.reason)}";
         yield return $"Owner's GBA bytes: {(one.owner_bytes is long bytes ? $"{bytes}" : NONE)}";
      }
   }

   private async Task open_manifests()
   {
      IReadOnlyList<string> names = await host.open_files(new FileQuestion("Open VM extension manifests", ".json",
                                                                           "*"));

      if (names.Count > 0)
      {
         load([.. names], [], null);
      }
   }

   private async Task open_folders()
   {
      if (await host.open_folder("The game's imported content") is string content)
      {
         string? build = await host.open_folder("The game's build folder (Cancel: none)");
         open_game(build is null ? [content] : [content, build]);
      }
   }

   private async Task add_usage()
   {
      IReadOnlyList<string> names = await host.open_files(new FileQuestion("Add usage records", ".json", "*"));

      if (names.Count > 0)
      {
         load(manifests, [.. usage, .. names], sizes);
      }
   }

   private async Task add_sizes()
   {
      if (await host.open_file(new FileQuestion("Add GBA sizes", ".txt", ".nm", "*")) is string name)
      {
         load(manifests, usage, name);
      }
   }
}
