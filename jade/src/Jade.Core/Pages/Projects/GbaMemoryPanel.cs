using Jade.Core.Builds;
using Jade.Core.Documents;
using Jade.Core.Panels;
using Jade.Core.Projects;

namespace Jade.Core.Pages.Projects;

/// <summary>The memory of the game's GBA programs: how a build folder checks it and what its programs take.</summary>
internal sealed class GbaMemoryPanel : PagePanel
{
   private const int RESERVE_STEP = 256;

   private static readonly IReadOnlyList<TableColumn> columns =
   [
      new("Program"), new("EWRAM used"), new("EWRAM free"), new("IWRAM code + data"), new("Stack"), new("Reserve"),
      new("Fits"),
   ];

   private readonly ProjectPage page;
   private List<MemoryReport> reports = [];
   private List<string> notes = [];
   private int selected;

   public GbaMemoryPanel(ProjectPage page)
   {
      this.page = page;
      page.build_folder.changed += () =>
      {
         show([], []);
      };
   }

   public override string id => "gba_memory";

   public override string title => "GBA memory";

   private int? game_arena
   {
      get
      {
         try
         {
            return page.project is Document project
               ? BuildSettings.rows(project).First(row => row.setting.key == BuildSettings.SCREEN_ARENA).value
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
      (LinkSettings? settings, string? problem) = read_settings();
      return new Column(
         page.build_folder.view("A configured build folder (its CMakeCache.txt); GBA folders are listed first", browse),
         new Group("Link settings (CMake cache of the build folder; read at the next build)",
                   settings_view(settings, problem)),
         new Group("Memory report (as the engine prints it after each GBA link)",
            report_view(settings)) { weight = 1 });
   }

   private Column settings_view(LinkSettings? settings, string? problem)
   {
      BuildSetting arena = BuildSettings.all.First(setting => setting.key == BuildSettings.SCREEN_ARENA);
      List<string> lines =
      [
         game_arena is int bytes
            ? $"This game's screen arena: {bytes} B ({BuildSettings.SCREEN_ARENA}, the Build settings tab)."
            : "Open a project to see its screen arena setting.",
      ];

      if (settings?.arena is int all_games)
      {
         lines.Add($"The folder's {BuildFolder.ARENA} = {all_games} B overrides it.");
      }

      if (settings?.is_gba == false)
      {
         lines.Add("This folder does not configure a GBA build: the settings apply to GBA links only.");
      }

      if (problem is not null)
      {
         lines.Add(problem);
      }

      return new Column(
         new Check($"Fail the link when the program does not fit ({BuildFolder.CHECKS})", settings?.checks ?? true,
                   on => set(BuildFolder.CHECKS, on ? "ON" : "OFF"))
         {
            enabled = settings is not null,
            tip = "Off only to measure a program that does not fit; never for a ROM that runs",
         },
         new NumberField($"Stack reserve ({BuildFolder.RESERVE})", settings?.reserve, 0, BuildFolder.MAX_RESERVE,
                         value => set(BuildFolder.RESERVE, ((int)value).ToString()))
         {
            step = RESERVE_STEP, enabled = settings is not null,
         },
         new Row(new Check("Override every game's screen arena in this folder", settings?.arena is not null,
                           on => set(BuildFolder.ARENA, on ? (game_arena ?? arena.missing).ToString() : ""))
                 {
                    enabled = settings is not null,
                 },
                 new NumberField(null, settings?.arena ?? game_arena ?? arena.missing, arena.lowest, arena.highest,
                                 value => set(BuildFolder.ARENA, ((int)value).ToString()))
                 {
                    step = arena.multiple, enabled = settings?.arena is not null, key = "arena",
                 }),
         new Label(string.Join(' ', lines)));
   }

   private Column report_view(LinkSettings? settings)
   {
      List<string> lines = [];

      if (selected < reports.Count)
      {
         lines.AddRange(reports[selected].problems);
      }

      lines.AddRange(notes);

      if (selected < reports.Count && (settings?.arena ?? game_arena) is int arena and > 0)
      {
         lines.Add(reports[selected].arena_share(arena));
      }

      return new Column(
         new Row(new Button("Read the folder's programs", read_programs)
                 {
                    tip = "Each linked GBA program of the folder, read with nm (no build needed)",
                 },
                 new Button("Open build log...", () => attempt(open_log))
                 {
                    tip = "A saved build's output: its report lines and any link failure",
                 }),
         new Table(columns, reports.Select(IReadOnlyList<TableCell> (report) =>
         [
            report.name, $"{report.ewram_used} of {report.ewram_bytes}", report.ewram_free.ToString(),
            $"{report.iwram_used} of {report.iwram_bytes}", report.stack.ToString(), report.reserve.ToString(),
            new TableCell(report.fits ? "yes" : "NO") { style = report.fits ? TextStyle.Normal : TextStyle.Error },
         ]).ToList())
         {
            key = "programs", weight = 1, selected_row = reports.Count > 0 ? selected : -1,
            select = (row, _) =>
            {
               selected = row;
               refresh();
            },
         },
         new Label(string.Join('\n', lines)));
   }

   private (LinkSettings? settings, string? problem) read_settings()
   {
      try
      {
         return (page.build_folder.folder?.settings(), null);
      }
      catch (Exception e) when (e is DocumentError or IOException or UnauthorizedAccessException)
      {
         return (null, e.Message);
      }
   }

   private void set(string name, string value)
   {
      if (page.build_folder.folder is BuildFolder folder && attempt(() => folder.set(name, value)))
      {
         say($"{name} = {(value.Length > 0 ? value : "(default)")} in {Path.GetFileName(folder.path)} (read at the " +
             "next build)");
      }
   }

   private async void read_programs()
   {
      if (page.build_folder.folder is not BuildFolder folder)
      {
         return;
      }

      try
      {
         (List<MemoryReport> found, List<string> problems) = await host.background(folder.memory_reports);
         show(found, found.Count + problems.Count > 0
                 ? problems.Select(problem => $"not read: {problem}").ToList()
                 : [$"not read: no linked GBA program (*.elf) in {folder.path}"]);
      }
      catch (Exception e) when (e is DocumentError or IOException or UnauthorizedAccessException)
      {
         show([], [e.Message]);
      }
   }

   private async Task open_log()
   {
      if (await host.open_file(new FileQuestion("Build log", ".log", ".txt", "*")) is string file)
      {
         (List<MemoryReport> found, List<string> failures) = MemoryReport.read_log(File.ReadAllText(file));
         show(found, found.Count + failures.Count > 0
                 ? failures.Select(failure => $"link failed: {failure}").ToList()
                 : [$"{Path.GetFileName(file)} has no GBA memory report lines"]);
      }
   }

   private async Task browse()
   {
      if (await host.open_folder("Build folder") is string path)
      {
         page.build_folder.use(path);
      }
   }

   private void show(List<MemoryReport> found, List<string> lines)
   {
      reports = found;
      notes = lines;
      selected = 0;
      refresh();
   }
}
