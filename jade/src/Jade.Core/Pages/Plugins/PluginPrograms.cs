using Jade.Core.Builds;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Pages.Projects;
using Jade.Core.Panels;
using Jade.Core.Plugins;

namespace Jade.Core.Pages.Plugins;

/// <summary>
/// The Python programs of the game's plugins that run beside this one, on the saved game: windows, editors and
/// commands. They go on when a page is hidden: they hold work of their own.
/// </summary>
internal sealed class PluginPrograms(ProjectPage page) : Panel
{
   /// <summary>The Python editor's program for the bestiary.</summary>
   public const string BESTIARY_EDITOR = "bestiary-editor";

   /// <summary>The bestiary, for <see cref="open_editor"/>.</summary>
   public const string BESTIARY = "bestiary";

   private const string TOOL = "capsule-studio";
   private const string WINDOW_TOOL = "plugin-panel";
   private const string RUN_COMMAND = "Run command";
   private const double LOG_HEIGHT = 180;
   private const int LINES_KEPT = 5000;

   private static readonly TimeSpan look_interval = TimeSpan.FromMilliseconds(200);

   private readonly List<string> lines = [];
   private readonly List<(string title, IRunningProgram program)> running = [];
   private Dictionary<string, DateTime> written = [];
   private IDisposable? looking;

   public override string id => "programs";

   public override string title => "Plugins";

   public override Node view() => log() ?? new Column();

   /// <summary>Opens a plugin's window.</summary>
   public void open(PluginWindow window) => attempt(() => open_window(window));

   /// <summary>Opens one of the Python editors on the game.</summary>
   /// <param name="name">What it is called.</param>
   /// <param name="tool">Its program.</param>
   /// <param name="file">The file it opens, as the project manifest names it.</param>
   public void open_editor(string name, string tool, string file) => attempt(() => start_editor(name, tool, file));

   /// <summary>Asks for a command's arguments and runs it.</summary>
   public void run(PluginCommand command) => attempt(() => run_command(command));

   private async Task open_window(PluginWindow window)
   {
      if (await is_saved())
      {
         start(window.title, PythonEditor.tool(WINDOW_TOOL, window.id, page.project!.path));
      }
   }

   private async Task start_editor(string name, string tool, string file)
   {
      string path = file == BESTIARY ? page.project!.path
         : ProjectManifest.files_of(page.project!).GetValueOrDefault(file) ??
           throw new DocumentError($"the game has no {file}");

      if (await is_saved())
      {
         start(name, PythonEditor.tool(tool, path));
      }
   }

   private async Task run_command(PluginCommand command)
   {
      CommandForm form = new(command);

      if ((command.arguments.Count == 0 || await host.show_form(form.title, form, "Run", () => form.is_complete)) &&
          await is_saved())
      {
         start(form.title, PythonEditor.tool(TOOL, ["--project", page.project!.path, command.group, command.name,
                                                    .. form.arguments]));
      }
   }

   /// <summary>The programs read the game's files, so changes are saved first.</summary>
   private async Task<bool> is_saved()
   {
      if (page.workspace.unsaved.Count == 0)
      {
         return true;
      }

      if (page.studio is null || !await host.confirm(RUN_COMMAND, "It works on the saved game. Save all changes first?",
                                                     "Save all"))
      {
         return false;
      }

      return page.studio.save_all();
   }

   private void start(string name, List<string> command)
   {
      add([$"$ {CommandText.join(command)}"]);

      if (running.Count == 0)
      {
         written = times();
      }

      running.Add((name, Programs.start(command, ProjectManifest.game_folder(page.project!),
                                              new Dictionary<string, string>
                                              {
                                                 [EngineFolder.VARIABLE] = EngineFolder.required,
                                              })));
      looking ??= host.repeat(look_interval, look);
   }

   /// <summary>Takes what the programs printed; after one ended, shows the files it changed.</summary>
   private void look()
   {
      List<string> ended = [];
      bool has_news = false;

      foreach ((string name, IRunningProgram program) in running.ToList())
      {
         int? code = program.exit_code;
         List<string> printed = program.new_lines().Select(line => line.text).ToList();
         add(printed);
         has_news |= printed.Count > 0 || code is not null;

         if (code is not null)
         {
            add([$"{name} ended (exit status {code})"]);
            ended.Add(name);
            running.Remove((name, program));
            program.Dispose();
         }
      }

      if (running.Count == 0)
      {
         looking?.Dispose();
         looking = null;
      }

      if (ended.Count > 0)
      {
         attempt(() => show_changes(string.Join(", ", ended)));
      }
      else if (has_news)
      {
         refresh();
      }
   }

   private async Task show_changes(string by)
   {
      Dictionary<string, DateTime> now = times();
      List<string> changed = now.Where(file => written.TryGetValue(file.Key, out DateTime before) &&
                                               before != file.Value).Select(file => file.Key).ToList();
      written = now;

      if (changed.Count == 0 || page.studio is not Studio studio)
      {
         return;
      }

      string names = string.Join('\n', changed.Select(Path.GetFileName));

      if (page.workspace.unsaved.Count > 0 && !await host.confirm(
             "Plugins", $"{by} changed these files:\n\n{names}\n\nOpen the game again? The changes that are not saved " +
                    "here are lost.", "Open again"))
      {
         return;
      }

      string page_id = studio.page.id;
      string? panel_id = (studio.page as TabbedPage)?.panel.id;
      await studio.open_again();
      studio.show_page(page_id);

      if (panel_id is not null)
      {
         ((TabbedPage)studio.page).show_panel(panel_id);
      }

      say($"{by} changed {changed.Count} file(s); the game was opened again");
   }

   private Dictionary<string, DateTime> times()
   {
      return page.workspace.documents.ToDictionary(document => document.path,
                                                   document => File.GetLastWriteTimeUtc(document.path));
   }

   // -- what they print -------------------------------------------------------------------------------------------

   /// <summary>What the programs print, with buttons; null while nothing was started.</summary>
   public Column? log()
   {
      return lines.Count == 0 ? null : new Column(
         new Row(new Label(running.Count == 0 ? "Output"
            : $"Running: {string.Join(", ", running.Select(r => r.title))}")
                 {
                    weight = 1,
                 },
                 new Button("Stop", stop_programs) { enabled = running.Count > 0 },
                 new Button("Clear", () =>
                 {
                    lines.Clear();
                    refresh();
                 })),
         new CodeField(string.Join('\n', lines), _ => { }, _ => [])
         {
            key = "output", weight = 1, read_only = true, goto_line = lines.Count, goto_request = lines.Count,
         })
      {
         height = LOG_HEIGHT,
      };
   }

   private void stop_programs()
   {
      foreach ((_, IRunningProgram program) in running)
      {
         program.stop();
      }
   }

   private void add(IEnumerable<string> more)
   {
      lines.AddRange(more);
      lines.RemoveRange(0, Math.Max(0, lines.Count - LINES_KEPT));
   }
}
