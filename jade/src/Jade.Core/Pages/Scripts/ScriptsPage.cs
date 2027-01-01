using Jade.Core.Compilers.Scripts;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Panels;
using Jade.Core.Scripts;

namespace Jade.Core.Pages.Scripts;

/// <summary>The Scripts page: the outline, the sources with their problems, and the manifest's settings.</summary>
public sealed class ScriptsPage : StudioPage
{
   private const double SIDE = 1;
   private const double MIDDLE = 4;
   private const string SETTINGS = "settings";
   private const string FILE_EXTENSION = ".json";

   private static readonly (string kind, string heading)[] groups =
   [
      ("script", "Scripts"), ("flag", "Flags"), ("var", "Variables"), ("const", "Constants"), ("native", "Natives"),
      ("map", "Maps"), ("movement", "Movements"), ("mart", "Marts"), ("step", "Route steps"),
   ];

   private readonly PlaceholdersPanel placeholders_panel;
   private readonly ScriptSettings settings;
   private readonly Dictionary<Document, int> seen = [];

   private ScriptColors? colors;
   private Document? changed_last;
   private string? shown_source;
   private string side_tab = SETTINGS;
   private string? selected_name;
   private string? failure;
   private (int line, int column, int request) place = (0, 1, 0);
   private (string text, int request) insertion = ("", 0);
   private int check_number;

   /// <summary>Makes the page.</summary>
   public ScriptsPage()
   {
      placeholders_panel = new PlaceholdersPanel(this);
      settings = new ScriptSettings(this);

      foreach (Panel panel in inner_panels)
      {
         panel.status += say;
         panel.changed += refresh;
      }
   }

   /// <inheritdoc/>
   public override string id => "scripts";

   /// <inheritdoc/>
   public override string title => "Scripts";

   /// <inheritdoc/>
   public override string file_key => "scripts";

   /// <summary>The open scripts, or null.</summary>
   public ScriptProject? project { get; private set; }

   /// <summary>What the compiler said last, or null.</summary>
   public ScriptCheck? check { get; private set; }

   /// <summary>The source shown, or null.</summary>
   public string? source => project?.sources.Contains(shown_source ?? "") == true ? shown_source
      : project?.sources.FirstOrDefault();

   /// <summary>The check's result in one line, or why there is none.</summary>
   public string summary => failure ?? check?.summary ?? "";

   /// <inheritdoc/>
   public override IReadOnlyList<Document> documents => project?.documents ?? [];

   /// <inheritdoc/>
   public override IReadOnlyList<Menu> menus => [script_menu()];

   /// <inheritdoc/>
   protected override IEnumerable<Panel> inner_panels => [placeholders_panel, settings];

   /// <summary>What was changed last, as far as it is in sight: the source shown, or the manifest.</summary>
   protected override Document? undo_document
   {
      get
      {
         Document? shown = source is null ? null : project?.document_of(source);

         if (side_tab != SETTINGS)
         {
            return project?.manifest;
         }

         Document? last = changed_last == project?.manifest ? project?.manifest : shown;
         return last?.undo_label is null && last?.redo_label is null ? shown ?? project?.manifest : last;
      }
   }

   // -- what is shown ---------------------------------------------------------------------------------------------

   /// <inheritdoc/>
   public override Node view()
   {
      if (project is null)
      {
         return new Column(new Label("This game has no scripts yet", TextStyle.Heading),
                           new Label("Open a game's scripts manifest (scripts.json) or create one to write scripts, " +
                                     "flags and variables."),
                           new Row(new Button("Open scripts...", () => attempt(choose_scripts)),
                                   new Button("New scripts...", () => attempt(new_scripts))));
      }

      Panel side = side_tab == SETTINGS ? settings : placeholders_panel;
      return new Split(true, outline_view() with { weight = SIDE },
                       new Split(false, sources_view() with { weight = MIDDLE }, problems_view() with { weight = 1 })
                       {
                          weight = MIDDLE,
                       },
                       new Tabs([new Tab(SETTINGS, "Settings"), new Tab(placeholders_panel.id, "Placeholders")],
                                side_tab, show_side, new Embedded(side) { key = side.id, weight = 1 })
                       {
                          weight = SIDE,
                       });
   }

   /// <summary>Shows the settings or the placeholders beside the sources.</summary>
   /// <param name="tab">The tab.</param>
   public void show_side(string tab)
   {
      side_tab = tab;
      refresh();
   }

   /// <summary>Shows a place of a source.</summary>
   /// <param name="wanted">The source.</param>
   /// <param name="line">The line, from 1.</param>
   /// <param name="column">The column, from 1.</param>
   public void go_to(string wanted, int line, int column = 1)
   {
      if (project?.sources.Contains(wanted) == true)
      {
         shown_source = wanted;
         place = (Math.Max(line, 1), Math.Max(column, 1), place.request + 1);
         refresh();
      }
   }

   private EntryList outline_view()
   {
      List<ListEntry> entries =
      [
         new("sources", "Sources")
         {
            detail = project!.sources.Count.ToString(), selectable = false,
            entries = project.sources.Select(name => new ListEntry($"source:{name}", name + unsaved_mark(name)))
                             .ToList(),
         },
      ];

      foreach ((string kind, string heading) in groups)
      {
         List<ScriptName> names = check?.of_kind(kind).ToList() ?? [];
         entries.Add(new ListEntry(kind, heading)
         {
            detail = names.Count.ToString(), selectable = false,
            entries = names.Select(item => new ListEntry($"{kind}:{item.name}", item.name)
            {
               detail = item.detail, tip = $"{item.file}:{item.line}",
            }).ToList(),
         });
      }

      return new EntryList(entries, selected_name, select)
      {
         key = "outline", activate = jump,
         menu = entry => named(entry) is null ? []
            : [new MenuEntry("Rename...", () => attempt(() => ask_rename(entry))) { shortcut = "F2" }],
      };
   }

   private Tabs sources_view()
   {
      List<Tab> tabs = project!.sources.Distinct()
                               .Select(name => new Tab(name, Path.GetFileName(name) + unsaved_mark(name))).ToList();
      string shown = source ?? "";
      Node content = source is null
         ? new Label("The manifest lists no sources yet: Script > Add source...")
         : project.is_unreadable(shown)
            ? new Label($"{shown} is not UTF-8 text: convert it to UTF-8 to edit it here", TextStyle.Warning)
            : code_view(shown);
      return new Tabs(tabs, shown, name =>
      {
         shown_source = name;
         refresh();
      }, content);
   }

   private CodeField code_view(string name)
   {
      List<ScriptMessage> problems = check?.messages.Where(message => message.file == name).ToList() ?? [];
      return new CodeField(project!.text_of(name), text => attempt(() => project.set_text(name, text)),
                           text => (colors ??=
                              new ScriptColors(EngineFolder.path is null ? [] : ScriptWords.keywords()))
                              .spans(text, problems))
      {
         key = $"code:{name}", weight = 1, complete = complete, goto_line = place.line, goto_column = place.column,
         goto_request = place.request, insert_text = insertion.text, insert_request = insertion.request,
         help = (text, at) => help(text, at, problems),
      };
   }

   private Table problems_view()
   {
      List<ScriptMessage> messages = check?.messages.ToList() ?? [];
      string manifest = Path.GetFileName(project!.manifest.path);
      return new Table([new TableColumn("") { width = 70 }, new TableColumn("Where") { width = 200 },
                        new TableColumn("Problem")],
                       messages.Select(IReadOnlyList<TableCell> (message) =>
                       [
                          new TableCell(message.is_error ? "error" : "warning")
                          {
                             style = message.is_error ? TextStyle.Error : TextStyle.Warning,
                          },
                          (message.file.Length > 0 ? message.file : manifest) +
                          (message.line > 0 ? $":{message.line}" : ""),
                          message.message,
                       ]).ToList())
      {
         key = "problems", activate = (row, _) =>
         {
            if (messages[row].file.Length > 0)
            {
               go_to(messages[row].file, messages[row].line, messages[row].column);
            }
         },
      };
   }

   private string unsaved_mark(string name) => project?.document_of(name)?.dirty == true ? " *" : "";

   private (int start, IReadOnlyList<string> words) complete(string text, int cursor)
   {
      string before = text[..cursor];
      int start = cursor;

      while (start > 0 && (char.IsLetterOrDigit(text[start - 1]) || text[start - 1] == '_'))
      {
         start--;
      }

      return (start, EngineFolder.path is null ? [] : ScriptWords.completions(
                 before, check?.names() ?? new Dictionary<string, IReadOnlyList<string>>()));
   }

   private static string? help(string text, int at, List<ScriptMessage> problems)
   {
      int line = text.AsSpan(0, Math.Clamp(at, 0, text.Length)).Count('\n') + 1;
      List<string> said = problems.Where(problem => problem.line == line).Select(problem => problem.message).ToList();

      if (said.Count > 0)
      {
         return string.Join('\n', said);
      }

      (int start, int length) = ScriptColors.word_at(text, at);
      return length > 0 ? ScriptWords.help(text[..start], text.Substring(start, length)) : null;
   }

   // -- the outline -----------------------------------------------------------------------------------------------

   private void select(string entry)
   {
      selected_name = entry;
      refresh();
   }

   private void jump(string entry)
   {
      selected_name = entry;

      if (named(entry) is ScriptName item)
      {
         go_to(item.file, item.line);
      }
      else if (entry.StartsWith("source:", StringComparison.Ordinal))
      {
         go_to(entry["source:".Length..], 1);
      }
   }

   private ScriptName? named(string? entry)
   {
      return check?.items.FirstOrDefault(item => $"{item.kind}:{item.name}" == entry);
   }

   // -- commands --------------------------------------------------------------------------------------------------

   private Menu script_menu()
   {
      bool is_open = project is not null;
      return new Menu("Script",
      [
         new MenuEntry("New scripts...", () => attempt(new_scripts)),
         new MenuEntry("Open scripts...", () => attempt(choose_scripts)),
         new MenuEntry("Add source...", () => attempt(ask_source)) { enabled = is_open },
         new MenuEntry("Save source", () => attempt(save_source)) { enabled = is_open && source is not null },
         new MenuEntry(),
         new MenuEntry("Check", run_check) { shortcut = "F7", enabled = is_open },
         new MenuEntry("Declare flag or variable...", () => attempt(() => ask_declaration()))
         {
            enabled = source is not null,
         },
         new MenuEntry("Rename...", () => attempt(ask_rename))
         {
            shortcut = "F2", enabled = is_open,
         },
         new MenuEntry("Insert statement")
         {
            enabled = source is not null,
            entries = ScriptWords.templates.Select(
               template => new MenuEntry(template.Key, () => insert(template.Value))).ToList(),
         },
      ]);
   }

   /// <summary>Puts a text in at the cursor of the source shown.</summary>
   /// <param name="text">The text.</param>
   public void insert(string text)
   {
      insertion = (text, insertion.request + 1);
      refresh();
   }

   /// <summary>Asks for a flag or variable and declares it.</summary>
   internal async Task ask_declaration()
   {
      if (project is not ScriptProject scripts || source is null)
      {
         return;
      }

      DeclarationForm form = new(scripts, source);

      if (await host.show_form("Declare a flag or variable", form, "OK"))
      {
         try
         {
            say($"{form.source}: {scripts.declare(form.source, form.declaration)}");
         }
         catch (DocumentError e)
         {
            await host.tell("Declare", e.Message);
         }
      }
   }

   /// <summary>Asks for the new name of the outline's selected declaration (or for both names) and renames
   /// it.</summary>
   internal Task ask_rename() => ask_rename(selected_name);

   private async Task ask_rename(string? entry)
   {
      string? old_name = named(entry)?.name ?? (await host.ask_text("Rename", "Name to rename:"))?.Trim();

      if (project is null || old_name is null or "" ||
          (await host.ask_text("Rename", $"New name for {old_name}:", old_name))?.Trim() is not { Length: > 0 } name ||
          name == old_name)
      {
         return;
      }

      try
      {
         say($"Renamed {old_name} to {name} in {project.rename(old_name, name)} place(s)");
      }
      catch (DocumentError e)
      {
         await host.tell("Rename", e.Message);
      }
   }

   /// <summary>Asks for a source to add.</summary>
   internal async Task ask_source()
   {
      FileQuestion question = new("Add a source", ".cscript") { folder = project!.folder, name = "new.cscript" };

      if (await host.save_file(question) is not string path)
      {
         return;
      }

      try
      {
         string name = PathText.relative(path, project.folder);
         project.add_source(name);
         go_to(name, 1);
      }
      catch (DocumentError e)
      {
         await host.tell("Add source", e.Message);
      }
   }

   private void save_source()
   {
      if (source is string name && project?.document_of(name) is Document document)
      {
         document.save();
         say($"Saved {name}");
      }
   }

   private async Task new_scripts()
   {
      if (await host.save_file(new FileQuestion("New scripts manifest", FILE_EXTENSION) { name = "scripts.json" }) is
             string path && await can_leave())
      {
         ScriptProject.create(path).close();
         open(path);
      }
   }

   private async Task choose_scripts()
   {
      if (await host.open_file(new FileQuestion("Open scripts", FILE_EXTENSION)) is string path && await can_leave())
      {
         open(path);
      }
   }

   private async Task<bool> can_leave()
   {
      if (!dirty)
      {
         return true;
      }

      bool? answer = await host.ask_to_save("Save all changes first?");

      if (answer == true)
      {
         save();
      }

      return answer is not null;
   }

   // -- the open scripts ------------------------------------------------------------------------------------------

   /// <inheritdoc/>
   protected override void open_file(string path)
   {
      project = ScriptProject.open(path, workspace, this);
      note_changes();
      run_check();
   }

   /// <inheritdoc/>
   protected override void close_file()
   {
      project?.close();
      project = null;
      check = null;
      colors = null;
      changed_last = null;
      failure = null;
      check_number++;
      seen.Clear();
   }

   /// <inheritdoc/>
   public override void documents_changed()
   {
      if (note_changes())
      {
         run_check();
      }

      refresh();
   }

   /// <summary>Compiles the scripts in the background and shows what the compiler says.</summary>
   public async void run_check()
   {
      if (project is null)
      {
         return;
      }

      int number = ++check_number;
      Func<ScriptCheck> work = project.prepare_check();
      (ScriptCheck? found, string? problem) = await host.background(() => run(work));

      // A newer check may have started meanwhile, or another game been opened.
      if (number != check_number)
      {
         return;
      }

      check = found ?? check;
      failure = problem;
      say(problem is not null ? problem : $"{(check!.is_right ? "Compiles" : "Does not compile")}: {check.summary}");
      refresh();
   }

   private static (ScriptCheck?, string?) run(Func<ScriptCheck> work)
   {
      try
      {
         return (work(), null);
      }
      catch (DocumentError e)
      {
         return (null, e.Message);
      }
      catch (Exception e)
      {
         // A fault of the compiler must not stop the typing.
         return (null, $"The script compiler failed: {e.GetType().Name}: {e.Message}");
      }
   }

   private bool note_changes()
   {
      bool is_changed = false;

      foreach (Document document in documents)
      {
         if (!seen.TryGetValue(document, out int revision) || revision != document.revision)
         {
            changed_last = document;
            is_changed = true;
            seen[document] = document.revision;
         }
      }

      return is_changed;
   }
}
