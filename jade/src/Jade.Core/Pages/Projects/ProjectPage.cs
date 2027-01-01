using Jade.Core.Documents;
using Jade.Core.Pages.Plugins;

namespace Jade.Core.Pages.Projects;

/// <summary>The project page: what the project manifest itself says of the game and its build.</summary>
public sealed class ProjectPage : TabbedPage
{
   private readonly CodePagePanel code_page;
   private readonly FieldFramePanel field_frame;
   private readonly IReadOnlyList<PagePanel> always;
   private readonly PluginsPanel plugin_list;
   private readonly PluginDataPanel plugin_data;
   private readonly PluginTabs plugin_tabs;

   /// <summary>Creates the page.</summary>
   public ProjectPage()
   {
      build_folder = new BuildFolderChoice(this);
      code_page = new CodePagePanel(this);
      field_frame = new FieldFramePanel(this, () => project);
      always = [new BuildSettingsPanel(this), new GbaMemoryPanel(this), new BuildUsagePanel(this), code_page, field_frame];
      plugins = new OpenPlugins(this);
      programs = new PluginPrograms(this);
      programs.status += say;
      plugin_checks = new PluginChecks(this);
      plugin_tabs = new PluginTabs(this, PluginTabs.PROJECT);
      plugin_list = new PluginsPanel(this);
      plugin_data = new PluginDataPanel(this);
   }

   /// <inheritdoc/>
   public override string id => "project";

   /// <inheritdoc/>
   public override string title => "Project";

   /// <inheritdoc/>
   public override string file_key => ProjectManifest.ITSELF;

   /// <inheritdoc/>
   public override IReadOnlyList<PagePanel> panels
   {
      get
      {
         plugins.look();
         return
         [
            .. always,
            .. plugins.has_connector ? [plugin_data] : Array.Empty<PagePanel>(),
            .. plugins.plugins.Count > 0 || plugins.problem is not null ? [plugin_list] : Array.Empty<PagePanel>(),
            .. plugin_tabs.panels,
         ];
      }
   }

   /// <inheritdoc/>
   public override IReadOnlyList<Document> documents =>
      ((Document?[])[project, code_page.document, field_frame.document]).OfType<Document>().ToList();

   /// <summary>The project manifest and its code page are saved together.</summary>
   internal override IReadOnlyList<Document> saved_now =>
      documents.Where(document => document.dirty).SelectMany(Document.unsaved_with).Distinct()
               .Where(document => document.dirty).ToList();

   /// <summary>The build folder the panels read.</summary>
   internal BuildFolderChoice build_folder { get; }

   /// <summary>The plugins the game lists.</summary>
   internal OpenPlugins plugins { get; }

   /// <summary>The plugins' programs that run beside this one.</summary>
   internal PluginPrograms programs { get; }

   /// <summary>What the plugins find wrong.</summary>
   internal PluginChecks plugin_checks { get; }

   /// <summary>The project manifest, or null.</summary>
   internal Document? project { get; private set; }

   /// <inheritdoc/>
   protected override Jade.Core.Panels.Node closed_view() => new Jade.Core.Panels.Label("No project open.");

   /// <inheritdoc/>
   protected override void open_file(string path) => project = ProjectManifest.open(path, workspace, this);

   /// <inheritdoc/>
   protected override void close_file()
   {
      project = null;
      code_page.close();
      field_frame.close();
      build_folder.close();
   }
}
