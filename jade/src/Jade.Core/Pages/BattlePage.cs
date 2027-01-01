using Jade.Core.Battles;
using Jade.Core.Documents;
using Jade.Core.Pages.Battles;
using Jade.Core.Pages.Battles.Logic;
using Jade.Core.Pages.Games;
using Jade.Core.Pages.Native;
using Jade.Core.Pages.Plugins;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>The page for a game's battles: their content, their structure and their logic.</summary>
public sealed class BattlePage : TabbedPage
{
   private const double NAVIGATOR_WIDTH = 220;
   private const int LONGEST_STATUS = 160;
   private const string PLUGIN_GROUP = "plugins";
   private const string PLUGIN_TITLE = "Plugins";
   private const string MIGRATE = "Migrate stages and chart";
   private const string NEW = "New battle data";
   private const string OPEN = "Open battle data";
   private const string COMPILES = "battle data compiles";

   private readonly List<(string id, string title, List<BattlePanel> panels)> groups;
   private readonly IReadOnlyList<PagePanel> own_panels;
   private readonly PluginTabs plugin_tabs;
   private string? single_file;
   private (string revisions, string? problem) checked_state = ("", null);

   /// <summary>Makes the page and its panels.</summary>
   public BattlePage()
   {
      groups =
      [
         ("content", "Content", BattlePanels.content(this)),
         ("structure", "Structure", BattlePanels.structure(this)),
         ("logic", "Logic", BattlePanels.logic(this)),
      ];
      plugin_tabs = new PluginTabs(this, PluginTabs.BATTLE);
      own_panels = groups.SelectMany(group => group.panels).ToList();
   }

   /// <inheritdoc/>
   public override string id => "battle";

   /// <inheritdoc/>
   public override string title => "Battle";

   /// <inheritdoc/>
   public override string file_key => "battle";

   /// <inheritdoc/>
   public override IReadOnlyList<PagePanel> panels => [.. own_panels, .. plugin_tabs.panels];

   /// <inheritdoc/>
   public override IReadOnlyList<Document> documents => project?.edited_documents ?? [];

   /// <inheritdoc/>
   public override IReadOnlyList<Menu> menus =>
   [
      new("Battle", [new MenuEntry($"{NEW}...", () => attempt(new_battle)),
                     new MenuEntry($"{OPEN}...", () => attempt(choose_battle)),
                     new MenuEntry(MIGRATE, migrate)
                     {
                        enabled = project is not null,
                        tip = "Stages and a type chart of an older version move into the stages list and the " +
                              "chart's tiers",
                     },
                     new MenuEntry("Validate", validate) { enabled = project is not null },
                     new MenuEntry(), .. groups.Select(group => new MenuEntry(group.title)
                     {
                        entries = group.panels.Select(one =>
                                                      new MenuEntry(one.title, () => show_panel(one.id))).ToList(),
                     }), .. plugin_menu()]),
   ];

   /// <inheritdoc/>
   public override IReadOnlyList<PagePart> parts
   {
      get
      {
         return file is null ? []
            : [
               .. groups.SelectMany(group => group.panels.Select(one => new PagePart(one.id, one.shown_title)
               {
                  group = group.title, tip = edits_text(one),
               })),
               .. plugin_tabs.panels.Select(one => new PagePart(one.id, one.title) { group = PLUGIN_TITLE }),
            ];
      }
   }

   /// <inheritdoc/>
   public override IReadOnlyList<Node> front_remarks =>
      project is null ? [] : new Node?[] { old_forms(project), status_line() }.OfType<Node>().ToList();

   /// <summary>The open battle, or null.</summary>
   internal BattleProject? project { get; private set; }

   /// <summary>What keeps the battle from compiling on any of the game's platforms, or null.</summary>
   internal string? problem
   {
      get
      {
         if (project is null)
         {
            return null;
         }

         if (checked_state.revisions != project.revisions)
         {
            checked_state = (project.revisions, project.target_problems().FirstOrDefault());
         }

         return checked_state.problem;
      }
   }

   /// <summary>A panel by its class.</summary>
   internal T panel_of<T>() where T : BattlePanel => panels.OfType<T>().First();

   /// <summary>Shows the logic of an owner ("move:Name") on the Effects page.</summary>
   internal void open_logic(string owner)
   {
      EffectsPanel effects = panel_of<EffectsPanel>();
      show_panel(effects.id);

      if (!effects.pick(owner))
      {
         say($"{owner}: not among the Effects page's owners");
      }
   }

   /// <summary>Shows a formula of the ruleset.</summary>
   internal void open_rule(string name)
   {
      FormulasPanel formulas = panel_of<FormulasPanel>();
      show_panel(formulas.id);
      formulas.pick(name);
   }

   /// <inheritdoc/>
   public override Node view()
   {
      if (base.view() is not Tabs { content: Node content } || project is null)
      {
         return closed_view();
      }

      return new Column(old_forms(project), new Split(true, navigator(), content) { weight = 1 }, status_line());
   }

   /// <inheritdoc/>
   protected override void open_file(string path)
   {
      single_file = null;

      try
      {
         project = BattleProject.open(path, workspace, this,
                                      OpenPlugins.of(this) is { } plugins ? plugins.follow_battle_rename : null);
      }
      catch (NeedsSplitException)
      {
         single_file = path;
         throw;
      }
   }

   /// <inheritdoc/>
   protected override void close_file() => project = null;

   /// <inheritdoc/>
   protected override Node closed_view()
   {
      return single_file is not string path ? no_battle_view()
         : new Column(new Label("Split battle data", TextStyle.Heading),
                      new Label($"{Path.GetFileName(path)} holds the battle structure that now lives in its own " +
                                "file. Splitting moves the values unchanged."),
                      new Button("Split it into two files", () => split(path)));
   }

   private Column no_battle_view()
   {
      return new Column(
         new Label("This game has no battle data.", TextStyle.Heading),
         new Label("Open a game's battle data (its battle.json) or create new battle data to start editing its " +
                   "content (species, moves, types, parties, presenters), its structure and its logic."),
         new Row(new Button($"{OPEN}...", () => attempt(choose_battle)) { primary = true },
                 new Button($"{NEW}...", () => attempt(new_battle))));
   }

   /// <summary>Makes battle data from a template and opens it.</summary>
   private async Task new_battle()
   {
      if (await can_leave() &&
          await new NewGameForm(false, studio is null ? [] : await studio.plugin_templates()).ask(host) is string made)
      {
         await open_battle(made);
      }
   }

   private async Task choose_battle()
   {
      if (await can_leave() && await host.open_file(new FileQuestion(OPEN, ".json")) is string path)
      {
         await open_battle(path);
      }
   }

   private async Task<bool> can_leave() => studio is null || await studio.settle_changes();

   private async Task open_battle(string path)
   {
      try
      {
         open(path);
      }
      catch (NeedsSplitException)
      {
         // The page offers to split it.
      }
      catch (Exception e) when (e is DocumentError or Compilers.ManifestError or IOException or
                                     UnauthorizedAccessException or System.Text.Json.JsonException)
      {
         await host.tell(OPEN, $"{path}: {e.Message}");
      }
   }

   private void split(string path)
   {
      attempt(() =>
      {
         string made = BattleSplit.run(path);
         open(path);
         say($"Split {Path.GetFileName(path)}: its structure moved to {Path.GetFileName(made)}");
      });
   }

   private Row? old_forms(BattleProject battle)
   {
      return !OldForms.are_used(battle) ? null : new Row(
         new Label("This battle data has stage or type chart data of an older version, which the engine no longer " +
                   "reads. The values move into the stages list and the chart's tiers (one undo step).",
                   TextStyle.Warning) { weight = 1 },
         new Button(MIGRATE, migrate) { primary = true }) { key = "old forms" };
   }

   private void migrate()
   {
      attempt(() =>
      {
         List<string> changed = [];
         project!.edit(MIGRATE, () => changed = OldForms.migrate(project));
         say(changed.Count > 0 ? $"Migrated: {string.Join(", ", changed)}" : "Nothing to migrate");
      });
   }

   private IEnumerable<MenuEntry> plugin_menu()
   {
      return plugin_tabs.panels is not { Count: > 0 } added ? []
         : [new MenuEntry(PLUGIN_TITLE)
         {
            entries = added.Select(one => new MenuEntry(one.title, () => show_panel(one.id))).ToList(),
         }];
   }

   private EntryList navigator()
   {
      List<ListEntry> entries = groups.Select(group => new ListEntry(group.id, group.title)
      {
         selectable = false, style = TextStyle.Heading, detail = file_text(group_document(group.id)),
         entries = group.panels.Select(one => new ListEntry(one.id, one.shown_title)
         {
            detail = one.edited is Document own && own != group_document(group.id) ? file_text(own) : null,
            tip = edits_text(one),
         }).ToList(),
      }).ToList();

      if (plugin_tabs.panels is { Count: > 0 } added)
      {
         entries.Add(new ListEntry(PLUGIN_GROUP, PLUGIN_TITLE)
         {
            selectable = false, style = TextStyle.Heading,
            entries = added.Select(one => new ListEntry(one.id, one.title)).ToList(),
         });
      }

      return new EntryList(entries, panel.id, show_panel) { key = "navigator", width = NAVIGATOR_WIDTH };
   }

   private Label status_line()
   {
      string text = problem is string wrong ? $"compile error: {wrong}" : COMPILES;
      return new Label(text.Length <= LONGEST_STATUS ? text : text[..LONGEST_STATUS] + "...",
                       problem is null ? TextStyle.Muted : TextStyle.Error) { key = "status", tip = text };
   }

   private static string? edits_text(BattlePanel panel)
   {
      return panel.edited is Document edited ? $"Edits {Path.GetFileName(edited.path)}" : null;
   }

   private Document? group_document(string group) => group switch
   {
      "content" => project?.battle,
      "structure" => project?.structure,
      _ => project?.ruleset,
   };

   private static string file_text(Document? document)
   {
      return document is null ? "" : Path.GetFileName(document.path) + (document.dirty ? " *" : "");
   }

   private void validate()
   {
      attempt(async () =>
      {
         if (problem is string wrong)
         {
            await host.tell("Validate", wrong);
         }
         else
         {
            say("The battle data compiles.");
         }
      });
   }
}
