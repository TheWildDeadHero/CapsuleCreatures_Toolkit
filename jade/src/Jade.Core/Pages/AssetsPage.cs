using Jade.Core.Assets;
using Jade.Core.Assets.Animation.Editors;
using Jade.Core.Assets.Boxes.Editors;
using Jade.Core.Assets.Doors.Editors;
using Jade.Core.Assets.Editors;
using Jade.Core.Assets.Extensions.Editors;
using Jade.Core.Assets.Menus.Editors;
using Jade.Core.Assets.Screens.Editors;
using Jade.Core.Assets.Tables.Editors;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Games;
using Jade.Core.Json;
using Jade.Core.Pages.Plugins;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>The page of a game's asset manifest: sprites, texts, fonts, screens and the files the manifest reads.
/// </summary>
public sealed class AssetsPage : TabbedPage
{
   private const string DEFAULT_NAME = "assets.json";

   private readonly IReadOnlyList<PagePanel> own_panels;
   private readonly PluginTabs plugin_tabs;
   private int validations;
   private int checked_revision = -1;

   /// <summary>Makes the page with its panels.</summary>
   public AssetsPage()
   {
      plugin_tabs = new PluginTabs(this, PluginTabs.ASSETS);
      own_panels =
      [
         new SpritePanel(this),
         new AnimScriptPanel(this),
         new AffinePanel(this),
         new ScanlinePanel(this),
         new SceneViewerPanel(this),
         new VmExtPanel(),
         new DoorPanel(this),
         new TextPanel(this),
         new CreditsPanel(this),
         new TextTablesPanel(this),
         new FontPanel(this),
         new TextBoxPanel(this),
         new MenuStylePanel(this),
         new ScreenGraphicsPanel(this),
         new ScreenPlanPanel(this),
         new ManifestPanel(this),
      ];
   }

   /// <inheritdoc/>
   public override string id => "assets";

   /// <inheritdoc/>
   public override string title => "Assets";

   /// <inheritdoc/>
   public override string file_key => "assets";

   /// <inheritdoc/>
   public override IReadOnlyList<PagePanel> panels => [.. own_panels, .. plugin_tabs.panels];

   /// <summary>The open manifest with its files, or null.</summary>
   public AssetSession? session { get; private set; }

   /// <summary>What compiling each asset said, by key; empty before the first check ends.</summary>
   public IReadOnlyDictionary<string, AssetReport> reports { get; private set; } =
      new Dictionary<string, AssetReport>();

   /// <summary>How many assets there are and whether they compile.</summary>
   public string summary { get; private set; } = "";

   /// <inheritdoc/>
   public override IReadOnlyList<Document> documents => session is null ? [] : [session.manifest, .. session.documents];

   /// <inheritdoc/>
   public override IReadOnlyList<Menu> menus =>
   [
      new Menu("Assets",
      [
         new MenuEntry("New manifest...", () => attempt(new_file)),
         new MenuEntry("Open manifest...", () => attempt(choose_file)),
         new MenuEntry("Save manifest as...", () => attempt(save_as)) { enabled = session is not null },
      ]),
   ];

   /// <inheritdoc/>
   public override IReadOnlyList<Node> front_remarks =>
      session is null ? [] : [new Label(summary, TextStyle.Muted) { key = "summary" }];

   /// <inheritdoc/>
   public override Node view()
   {
      return session is null ? base.view() : new Column([base.view() with { weight = 1 }, .. front_remarks]);
   }

   /// <inheritdoc/>
   public override void documents_changed()
   {
      base.documents_changed();
      validate();
   }

   /// <summary>The report of one asset, or null while there is none.</summary>
   public AssetReport? report_for(string? key) => key is null ? null : reports.GetValueOrDefault(key);

   /// <inheritdoc/>
   protected override void open_file(string path)
   {
      Document manifest = workspace.open(path, AssetCompiler.SCHEMA, this);
      manifest.data.array_or_new("assets");
      session = new AssetSession(manifest, workspace, this);
      checked_revision = -1;
      validate();
   }

   /// <inheritdoc/>
   protected override void close_file()
   {
      session = null;
      validations++;
      reports = new Dictionary<string, AssetReport>();
      summary = "";
   }

   /// <summary>Compiles every asset of a copy of the manifest, while the page stays usable.</summary>
   private async void validate()
   {
      if (session is not AssetSession current || current.manifest.revision == checked_revision)
      {
         return;
      }

      checked_revision = current.manifest.revision;
      int number = ++validations;
      Document copy = copy_of(current.manifest, current.manifest.path);
      Text.CodePage page = current.text.page;
      (List<string> problems, OrderedDictionary<string, AssetReport> found) =
         await host.background(() => copy.validate(page));

      // A newer check or another manifest came meanwhile.
      if (number != validations)
      {
         return;
      }

      reports = found;
      int bad = problems.Count + found.Values.Count(r => !r.ok);
      summary = $"{found.Count} assets \u00b7 {(bad > 0 ? $"{bad} with problems" : "all compile")}";

      if (problems.Count > 0)
      {
         summary += $": {string.Join("; ", problems)}";
      }

      base.documents_changed();
   }

   private static Document copy_of(Document manifest, string path)
   {
      Document copy = new(JsonValues.copy_object(manifest.data), path, manifest.schema);

      foreach ((string name, Compilers.PixelImage image) in manifest.pending)
      {
         copy.pending[name] = image;
      }

      return copy;
   }

   private async Task new_file()
   {
      if (await can_leave() && await host.save_file(new FileQuestion("New manifest", ".json") { name = DEFAULT_NAME })
          is string path)
      {
         Document.create(path, AssetCompiler.SCHEMA).save();
         open(path);
      }
   }

   private async Task choose_file()
   {
      if (!await can_leave() || await host.open_file(new FileQuestion("Open manifest", ".json")) is not string path)
      {
         return;
      }

      // Another kind of file is only shown, and the manifest stays open.
      if (studio is not null && JsonFile.is_other(path, AssetCompiler.SCHEMA))
      {
         await studio.show_other_file(path, "asset manifest");
         return;
      }

      open(path);
   }

   private async Task<bool> can_leave() => studio is null || await studio.settle_changes();

   /// <summary>Writes the manifest under another name and goes on with that file; its images go with it.</summary>
   private async Task save_as()
   {
      if (session is null ||
          await host.save_file(new FileQuestion("Save manifest", ".json") { name = DEFAULT_NAME }) is not string path)
      {
         return;
      }

      Document old = session.manifest;
      Document copy = copy_of(old, path);

      if (copy.folder != old.folder)
      {
         foreach (string name in DocumentImages.paths(old).Where(name => !copy.pending.ContainsKey(name)))
         {
            if (DocumentImages.read(old, name) is Compilers.PixelImage image)
            {
               copy.pending[name] = image;
            }
         }
      }

      if (PathText.real(path) == PathText.real(old.path))
      {
         old.save();
         return;
      }

      copy.save();
      old.restore(false);
      open(path);
      say($"Saved {path}");
   }
}
