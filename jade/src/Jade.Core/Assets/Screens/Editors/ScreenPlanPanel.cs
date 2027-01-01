using System.Text.Json;
using Jade.Core.Assets.Animation.Editors;
using Jade.Core.Assets.Editors;
using Jade.Core.Assets.Screens.Plans;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Screens.Editors;

/// <summary>Plans a screen: its layers, palettes, windows and sprites, how it fades and leaves; shown as the GBA would
/// and exported as a C++ header.</summary>
public sealed class ScreenPlanPanel : AssetPanel
{
   private const int ZOOM = 2;
   private const int ITEMS_WEIGHT = 2;
   private const int FORM_WEIGHT = 2;
   private const int PREVIEW_WEIGHT = 3;
   private const string NO_FADE = "(no transition)";
   private const string NEW_NAME = "menu";
   private const string PROBLEMS = "problems";
   private const string MEMORY = "memory";
   private const string TIMING = "timing";

   private static readonly Tab[] info_tabs =
      [new(PROBLEMS, "Problems"), new(MEMORY, "Video memory"), new(TIMING, "Exit timing")];

   private static readonly TableColumn[] transition_columns = [new("Transition"), new("Value", CellKind.Text)];

   private readonly FrameBar bar;
   private AssetSession? shown;
   private Document? file;
   private List<string> files = [];
   private string section = PlanFields.LAYERS;
   private int index = -1;
   private bool is_later;
   private bool has_guides;
   private string? fade;
   private string info = PROBLEMS;

   /// <summary>Makes the panel.</summary>
   public ScreenPlanPanel(AssetsPage page) : base(page)
   {
      bar = new FrameBar(this, refresh);
   }

   /// <inheritdoc/>
   public override string id => "screen_plans";

   /// <inheritdoc/>
   public override string title => "Screen plans";

   /// <inheritdoc/>
   public override Document? undo_document => file;

   private ScreenPlan plan => new(file?.data ?? []);

   private JsonObject? item => plan.items(section).ElementAtOrDefault(index);

   /// <inheritdoc/>
   public override void stop() => bar.stop();

   /// <inheritdoc/>
   public override void documents_changed()
   {
      if (page.session != shown)
      {
         // Another manifest: the plan before is closed.
         (shown, file) = (page.session, null);
      }

      files = shown is null ? [] : PlanFiles.of(shown.manifest);

      if (file is null && files.Count > 0)
      {
         try
         {
            show_plan(files[0]);
         }
         catch (Exception e) when (e is DocumentError or IOException or UnauthorizedAccessException or JsonException)
         {
            say(e.Message);
         }
      }

      refresh();
   }

   // -- the view ----------------------------------------------------------------------------------------------------

   /// <inheritdoc/>
   protected override Node content()
   {
      return new Column(file_row(), new Split(true, items_view(), form(), preview()) { weight = 1 });
   }

   private Row file_row()
   {
      List<string> paths = file is null || files.Contains(PathText.real(file.path)) ? files : [.. files, file.path];
      return new Row(
         new Choice("Plan", paths.Select(p => PathText.shown(p, manifest.folder)).ToList(),
                    file is null ? -1 : paths.FindIndex(p => p == file.path || p == PathText.real(file.path)),
                    i => attempt(() => show_plan(paths[i]))) { weight = 1 },
         new Button("New plan...", () => attempt(new_plan)) { tip = "A plan in the manifest's screens/ folder" },
         new Button("Open...", () => attempt(open_plan)) { tip = "A plan file anywhere" },
         new Button("Export C++...", () => attempt(export))
         {
            enabled = file is not null,
            tip = "A header with the plan's tables (layers::Plan, Step, Transition, places and tags)",
         }) { wraps = true };
   }

   private Column items_view()
   {
      bool on = file is not null;
      return new Column(
         new TextField("Name", plan.name, name => change("Plan name", p => PlanEdits.set_name(p, name.Trim())))
         {
            enabled = on, tip = "snake_case: the export's namespace (NAME_screen)",
         },
         new NumberField("Mode", plan.mode, 0, ScreenPlan.MODES - 1,
                         n => change("Display mode", p => PlanEdits.set_mode(p, (int)n)))
         {
            enabled = on, tip = "0: four text layers; 1: BG0-BG1 text, BG2 affine; 2: BG2-BG3 affine",
         },
         new EntryList(!on ? [] : PlanFields.SECTIONS.Select(section_entry).ToList(), id_of(section, index), choose)
         {
            key = "items", weight = 1, enabled = on,
         },
         new Row(
            new Button("Add", add_item) { enabled = on, tip = "An item in the chosen section" },
            new Button("Remove", remove_item) { enabled = item is not null },
            new Button("Up", () => move_item(-1)) { enabled = item is not null },
            new Button("Down", () => move_item(1)) { enabled = item is not null }) { wraps = true },
         new Label(!on ? "" : $"Window buffers: {plan.windows.Count} window(s), {plan.window_tiles} tiles, " +
                              $"{plan.window_bytes} bytes")
         {
            key = "storage",
            tip = "Tiles the screen gives its windows (window::attach(): a TileBuffer<W, H> each, in its arena block)",
         },
         new TextField("Frame steps", !on ? "" : string.Join(", ", plan.steps ?? []), set_steps)
         {
            enabled = on, tip = "The screen's frame order: screen::Step words (tasks, animate, build_oam ...)",
         },
         new Table(transition_columns, !on ? [] : ScreenPlan.TRANSITIONS.Select(transition_row).ToList())
         {
            key = "transitions", enabled = on, commit = (row, _, text) =>
               set_transition(ScreenPlan.TRANSITIONS[row], text),
            tip = $"A preset ({string.Join(", ", PlanFade.PRESETS)}) or a fade object, e.g. " +
                  """{"mask": "bg", "delay": 1, "from": 0, "to": 16, "color": "#f8f8f8"}""",
         },
         exit_row(on)) { weight = ITEMS_WEIGHT };
   }

   private static string id_of(string section, int index) => index < 0 ? section : $"{section}/{index}";

   private ListEntry section_entry(string name)
   {
      return new ListEntry(name, PlanItemForm.TITLES[name])
      {
         entries = plan.items(name).Select((i, at) =>
                                           new ListEntry(id_of(name, at), PlanItemForm.label_of(name, i))).ToList(),
      };
   }

   private IReadOnlyList<TableCell> transition_row(string which)
   {
      object? value = plan.transition(which);
      return [which, value as string ?? JsonText.format_flat(value)];
   }

   private Row exit_row(bool on)
   {
      PlanExit exit = plan.exit;
      List<string> others = shown is null ? []
         : PlanFiles.names(shown.manifest).Where(name => name != plan.name).ToList();
      return new Row(
         new Choice("Exit", PlanExit.CALLS.Select(call => $"{call}()").ToList(),
                    PlanExit.CALLS.ToList().IndexOf(exit.call),
                    i => set_exit(PlanExit.CALLS[i], exit.next))
         {
            enabled = on,
            tip = "close(): the out fade, then it leaves; close_now(): it faded itself and leaves at the end of the frame; " +
                  "replace() / replace_now(): the same, then the next screen",
         },
         new TextField("next", exit.next, next => set_exit(exit.call, next.Trim()))
         {
            enabled = on && exit.is_replacing, suggestions = others, weight = 1,
            tip = "The next screen's plan name (replace / replace_now)",
         }) { wraps = true };
   }

   private Column form()
   {
      string title = PlanItemForm.TITLES[section];
      return item is not JsonObject chosen
         ? new Column(new Label($"{title}: choose an item, or Add one") { key = "form title" }) { weight = FORM_WEIGHT }
         : new Column(
            new Label($"{title} {index}") { key = "form title" },
            new Scroll(PlanItemForm.view(section, chosen, assets(),
                                         set_field)) { weight = 1 }) { weight = FORM_WEIGHT };
   }

   /// <summary>The manifest the plan names: the open one, or a copy of its file; null when it cannot be read.</summary>
   private Document? assets()
   {
      string path = file is null ? manifest.path : PlanFiles.manifest_of(file);

      if (path == PathText.real(manifest.path))
      {
         return manifest;
      }

      try
      {
         return Document.open(path, AssetCompiler.SCHEMA);
      }
      catch (Exception e) when (e is DocumentError or IOException or UnauthorizedAccessException or JsonException)
      {
         return null;
      }
   }

   // -- the preview -------------------------------------------------------------------------------------------------

   private Column preview()
   {
      ScreenPlan shown_plan = plan;
      Document? sources = file is null ? null : assets();
      FadeState? state = null;

      try
      {
         int calls = fade is null ? 0 : PlanFade.of(shown_plan.transition(fade))?.frames(shown_plan.fade_style).Count ??
            0;
         bar.set_range(0, Math.Max(0, calls - 1));
         state = fade is null ? null : shown_plan.fade_at(fade, bar.frame);
      }
      catch (DocumentError)
      {
         // The problems say what is wrong with it.
      }

      string[] fades = [NO_FADE, .. ScreenPlan.TRANSITIONS];
      return new Column(
         new Row(
            new Check("later templates (layers::init())", is_later, on =>
                      show_with(() => is_later = on)) { key = "later" },
            new Check("guides", has_guides, on =>
                      show_with(() => has_guides = on)) { tip = "Window outlines and sprite boxes" })
         {
            wraps = true,
         },
         Choice.of(null, fades, fade ?? NO_FADE, name => show_with(() =>
         {
            bar.stop();
            fade = name == NO_FADE ? null : name;
         })) with { key = "fade" },
         bar.view("call") with { enabled = state is not null },
         new Label(fade is null ? "" : state is null ? $"{fade}: no fade"
                      : $"{fade}: call {bar.frame + 1} of {bar.last + 1}, BG {state.background} / OBJ {state.sprites} of " +
                        $"{PlanFade.FULL}") { key = "fade state" },
         new Split(
            false,
            sources is null ? new Label("") { weight = 1 }
               : new Scroll(picture(shown_plan, sources, state)) { weight = 1 },
            info_view(shown_plan, sources)) { weight = 1 }) { weight = PREVIEW_WEIGHT };
   }

   private Canvas picture(ScreenPlan shown_plan, Document sources, FadeState? state)
   {
      return new Canvas(Texts.ScreenPicture.WIDTH, Texts.ScreenPicture.HEIGHT,
                        (file, file?.revision, sources.revision, state, is_later, has_guides),
                        () => PlanPicture.draw(shown_plan, sources, is_later, state, has_guides))
      {
         zoom = ZOOM, key = "picture", checkered = false,
      };
   }

   private Tabs info_view(ScreenPlan shown_plan, Document? sources)
   {
      Node content = sources is null ? new Label("") : info switch
      {
         PROBLEMS => problems_view(PlanChecks.check(shown_plan, sources, is_later)),
         MEMORY => new Label(string.Join('\n', new PlanMemory(shown_plan, new PlanAssets(sources), is_later).lines()),
                             TextStyle.Mono) { key = MEMORY },
         _ => new Label(exit_timing(shown_plan)) { key = TIMING },
      };
      return new Tabs(info_tabs, info, chosen => show_with(() => info = chosen), new Scroll(content)) { weight = 1 };
   }

   private static Column problems_view(List<PlanProblem> found)
   {
      return found.Count == 0 ? new Column(new Label("ok: plan: no problems"))
         : new Column(found.Select((p, i) => (Node?)new Label($"{p}", p.is_error ? TextStyle.Error : TextStyle.Warning)
         {
            key = $"problem {i}",
         }).ToArray());
   }

   private static string exit_timing(ScreenPlan shown_plan)
   {
      try
      {
         return string.Join('\n',
                            shown_plan.exit.frames(shown_plan.out_calls).Select(f => $"frame {f.frame}: {f.text}"));
      }
      catch (DocumentError e)
      {
         return e.Message;
      }
   }

   private void show_with(Action set)
   {
      set();
      refresh();
   }

   // -- files -------------------------------------------------------------------------------------------------------

   private void show_plan(string path)
   {
      file = session.other_file(path, ScreenPlan.SCHEMA);
      (section, index) = (PlanFields.LAYERS, -1);
      bar.stop();
   }

   private async Task new_plan()
   {
      if (await ask_name("New screen plan", "Name (snake_case):", NEW_NAME) is string name)
      {
         show_plan(PlanFiles.create(manifest, name));
         files = PlanFiles.of(manifest);
      }
   }

   private async Task open_plan()
   {
      if (await host.open_file(new FileQuestion("Open screen plan", PlanFiles.ENDING, ".json")) is string path)
      {
         show_plan(path);
      }
   }

   private async Task export()
   {
      if (file is null || await host.save_file(new FileQuestion("Export screen plan", ".h")
                                               {
                                                  folder = file.folder, name = $"{plan.name}_screen.h",
                                               }) is not string path)
      {
         return;
      }

      File.WriteAllText(path, PlanExport.header(plan, Path.GetFileName(file.path)));
      int left = assets() is Document sources ? PlanChecks.check(plan, sources).Count : 0;
      say($"Wrote {path}{(left > 0 ? $" ({left} problem(s) remain: see Problems)" : "")}");
   }

   // -- edits -------------------------------------------------------------------------------------------------------

   private bool change(string label, Action<Document> edits)
   {
      return file is Document edited && attempt(() => edited.edit(label, () => edits(edited)));
   }

   private void choose(string id)
   {
      string[] parts = id.Split('/');
      (section, index) = (parts[0], parts.Length > 1 ? int.Parse(parts[1]) : -1);
      refresh();
   }

   private void set_field(string name, object value)
   {
      change($"Set {section} {name}", p => PlanEdits.set_item(p, section, index, name, value));
   }

   private void add_item()
   {
      int added = -1;

      if (change($"Add {section}", p => added = PlanEdits.add_item(p, section)))
      {
         index = added;
         refresh();
      }
   }

   private void remove_item()
   {
      int removed = index;
      index = -1;
      change($"Remove {section}", p => PlanEdits.remove_item(p, section, removed));
   }

   private void move_item(int by)
   {
      int to = index;

      if (change($"Move {section}", p => to = PlanEdits.move_item(p, section, index, by)))
      {
         index = to;
         refresh();
      }
   }

   private void set_steps(string text)
   {
      string[] steps = text.Split([',', ' ', '\t', '\n'], StringSplitOptions.RemoveEmptyEntries);

      if (!steps.SequenceEqual(plan.steps ?? []))
      {
         change("Frame steps", p => PlanEdits.set_steps(p, steps));
      }
   }

   private void set_transition(string which, string text)
   {
      text = text.Trim();

      try
      {
         object? value = text.StartsWith('{') ? JsonText.parse(text) : text;
         change($"Transition {which}", p => PlanEdits.set_transition(p, which, value));
      }
      catch (JsonException e)
      {
         refresh();
         say($"{which}: {e.Message}");
      }
   }

   private void set_exit(string call, string next)
   {
      PlanExit given = new(call, next);
      given = given.is_replacing ? given : given with { next = "" };

      if (given != plan.exit)
      {
         change("Exit", p => PlanEdits.set_exit(p, given.call, given.next));
      }
   }
}
