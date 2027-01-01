using System.Numerics;
using Jade.Core.Assets.Editors;
using Jade.Core.Compilers.Animation;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Animation.Editors;

/// <summary>Edits affine animations: their commands, a preview, the steps the engine takes, the C++ header.</summary>
public sealed class AffinePanel : AssetPanel
{
   private const string FILE_NAME = "anims" + AffineAnimations.FILE_ENDING;
   private const string NEW_NAME = "anim";
   private const int MOST_STEPS = 2000;
   private const int ZOOM = 4;
   private const int LEFT_WEIGHT = 2;
   private const int MIDDLE_WEIGHT = 4;
   private const int RIGHT_WEIGHT = 4;
   private const string UNUSED_COLOR = "#e0e0e0";

   private static readonly TableColumn[] command_columns =
   [
      new("Kind", CellKind.Choice) { options = AffineAnimations.KINDS }, new("X scale / count / target", CellKind.Text),
      new("Y scale", CellKind.Text), new("Rotation", CellKind.Text), new("Duration", CellKind.Text),
   ];

   private static readonly TableColumn[] step_columns =
   [
      .. new[] { "Step", "Cmd", "Left", "Loop", "X scale", "Y scale", "Rotation", "pa", "pb", "pc", "pd", "Note" }
         .Select(title => new TableColumn(title)),
   ];

   private readonly FrameBar bar;
   private AssetSession? shown;
   private Document? affine;
   private bool is_new;
   private int animation;
   private int command;
   private string added_kind = AffineAnimations.KINDS[0];
   private string shape = AffinePicture.SHAPES[0];
   private bool is_double = true;
   private int step_count = AffineRun.DEFAULT_STEPS;
   private List<AffineStep> steps = [];

   /// <summary>Makes the panel.</summary>
   public AffinePanel(AssetsPage page) : base(page)
   {
      bar = new FrameBar(this, refresh);
      bar.set_range(1, step_count);
   }

   /// <inheritdoc/>
   public override string id => "anim_affine";

   /// <inheritdoc/>
   public override string title => "Affine anims";

   /// <inheritdoc/>
   public override Document? undo_document => affine;

   private JsonArray animations => affine?.data.array("anims") ?? [];

   private JsonObject? current => animations.ElementAtOrDefault(animation) as JsonObject;

   private JsonArray commands => current?.array("cmds") ?? [];

   /// <inheritdoc/>
   public override void stop() => bar.stop();

   /// <inheritdoc/>
   public override void documents_changed()
   {
      if (page.session != shown)
      {
         // Another manifest: files of the one before are closed.
         shown = page.session;
         affine = null;
      }

      if (shown is not null && affine is null)
      {
         start_new();
      }

      simulate();
      refresh();
   }

   // -- the view ----------------------------------------------------------------------------------------------------

   /// <inheritdoc/>
   protected override Node content() => new Split(true, file_view(), command_view(), preview());

   private Column file_view()
   {
      string? name = current?.text("name");
      return new Column(
         new Label(affine is null || is_new ? "New file (not saved yet)"
                   : Path.GetFileName(affine.path)) { key = "file" },
         new Row(
            new Button("New", () => use(null)) { tip = "A new file with the sample animations" },
            new Button("Open...", () => attempt(open_file)),
            new Button("Save as...", () => attempt(save_as))
            {
               tip = "Name the file: the editor saves it with the manifest from then on",
            },
            new Button("Export C++...", () => attempt(export)) { tip = "af::Cmd arrays and their tables" })
         {
            wraps = true,
         },
         new EntryList(animations.Select((a, i) =>
                                         new ListEntry($"{i}", (a as JsonObject)?.text("name") ?? "")).ToList(),
                       $"{animation}", chosen => choose(int.Parse(chosen), 0)) { key = "animations", weight = 1 },
         new TextField(null, name ?? "", rename) { key = "name", enabled = current is not null },
         new Row(new Button("Add", add_animation) { key = "add animation" },
                 new Button("Remove", remove_animation) { key = "remove animation" })) { weight = LEFT_WEIGHT };
   }

   private Column command_view()
   {
      List<string> problems = affine is null ? [] : AffineAnimations.check(affine.data);
      return new Column(
         new Table(command_columns, commands.Select(command_row).ToList())
         {
            key = "commands", weight = 1, selected_row = command, commit = set_cell,
            select = (row, _) => choose(animation, row),
         },
         new Row(
            Choice.of(null, AffineAnimations.KINDS, added_kind, kind =>
            {
               added_kind = kind;
               refresh();
            }) with { key = "kind" },
            new Button("Add", add_command) { key = "add command", tip = "After the chosen command" },
            new Button("Remove", remove_command) { key = "remove command" },
            new Button("Up", () => move_command(-1)), new Button("Down", () => move_command(1))) { wraps = true },
         new Label(problems.Count > 0 ? string.Join('\n', problems) : "No problems: the C++ export is ready.",
                   style_of(problems.Count > 0)) { key = "problems" }) { weight = MIDDLE_WEIGHT };
   }

   private static IReadOnlyList<TableCell> command_row(object? value)
   {
      JsonObject? entry = value as JsonObject;
      string? kind = entry?.text("op");
      IReadOnlyList<string> fields = AffineAnimations.fields_of(kind);
      return
      [
         kind ?? "",
         .. Enumerable.Range(0, command_columns.Length - 1).Select(i => i < fields.Count
            ? new TableCell(entry!.ContainsKey(fields[i]) ? Compilers.PythonValues.text_of(entry[fields[i]]) : "")
            : new TableCell("") { enabled = false, background = UNUSED_COLOR }),
      ];
   }

   private Split preview()
   {
      AffineStep? step = steps.ElementAtOrDefault(bar.frame - 1);
      List<IReadOnlyList<TableCell>> rows = steps.Select(step_row).ToList();
      return new Split(
         false,
         new Column(
            step is null ? new Label("") { weight = 1 }
               : new Scroll(show(AffinePicture.draw(step.matrix, shape, is_double), ZOOM,
                                 (step.matrix, shape, is_double),
                                 "picture")) { weight = 1 },
            new Row(
               Choice.of(null, AffinePicture.SHAPES, shape, name =>
               {
                  shape = name;
                  refresh();
               }) with { key = "shape" },
               new Check("Double size", is_double, on =>
               {
                  is_double = on;
                  refresh();
               }),
               new NumberField("steps", step_count, 1, MOST_STEPS, number =>
               {
                  step_count = (int)number;
                  simulate();
                  refresh();
               })) { wraps = true },
            bar.view()) { weight = 1 },
         new Table(step_columns, rows)
         {
            key = "steps", weight = 1, selected_row = bar.frame - 1, select = (row, _) => bar.go_to(row + 1),
         }) { weight = RIGHT_WEIGHT };
   }

   private static IReadOnlyList<TableCell> step_row(AffineStep step)
   {
      return
      [
         $"{step.number}", $"{step.command}", $"{step.delay}", $"{step.loop}", hex(step.x_scale), hex(step.y_scale),
         hex(step.rotation), $"{step.matrix.pa}", $"{step.matrix.pb}", $"{step.matrix.pc}", $"{step.matrix.pd}",
         step.problem.Length > 0 ? step.problem : step.is_ended ? "ended" : "",
      ];
   }

   private static string hex(int value) => value < 0 ? $"-0x{-value:x3}" : $"0x{value:x4}";

   // -- the file ----------------------------------------------------------------------------------------------------

   private void start_new()
   {
      affine = new Document(AffineAnimations.sample(), Path.Combine(session.manifest.folder, FILE_NAME),
                            AffineAnimations.SCHEMA);
      affine.changed += page.documents_changed;
      (is_new, animation, command) = (true, 0, 0);
   }

   private void use(Document? opened)
   {
      if (opened is null)
      {
         start_new();
      }
      else
      {
         (affine, is_new, animation, command) = (opened, false, 0, 0);
      }

      simulate();
      refresh();
   }

   private async Task open_file()
   {
      if (await host.open_file(new FileQuestion("Open affine animations", AffineAnimations.FILE_ENDING, ".json"))
          is string path)
      {
         report("Open", () => use(session.other_file(path, AffineAnimations.SCHEMA)));
      }
   }

   private async Task save_as()
   {
      if (affine is null || await host.save_file(new FileQuestion("Save affine animations", ".json")
                                                 {
                                                    folder = affine.folder, name = FILE_NAME,
                                                 }) is not string path)
      {
         return;
      }

      if (report("Save", () => save_to(path)))
      {
         say($"Saved {Path.GetFileName(path)}");
      }
   }

   private void save_to(string path)
   {
      Document file = affine!;

      if (is_new)
      {
         file.changed -= page.documents_changed;
         file.save(path);
         session.add_saved(file);
         is_new = false;
      }
      else if (PathText.real(path) == PathText.real(file.path))
      {
         file.save();
      }
      else
      {
         Document copy = new(JsonValues.copy_object(file.data), path, AffineAnimations.SCHEMA);
         session.add_saved(copy);
         copy.save();
         affine = copy;
      }

      refresh();
   }

   private async Task export()
   {
      if (affine is null || await host.save_file(new FileQuestion("Export affine animations", ".h", ".hpp")
                                                 {
                                                    folder = affine.folder, name = "affine_anims.h",
                                                 }) is not string path)
      {
         return;
      }

      report("Export", () =>
      {
         string source = "";

         if (!is_new)
         {
            try
            {
               source = PathText.relative(affine.path, Path.GetDirectoryName(Path.GetFullPath(path))!);
            }
            catch (DocumentError)
            {
               // On another drive only the name says where it comes from.
               source = Path.GetFileName(affine.path);
            }
         }

         bool is_written = AffineAnimations.write_if_changed(path, AffineAnimations.export(affine.data, source));
         say(Path.GetFileName(path) is string name && is_written ? $"Wrote {name}"
             : $"{Path.GetFileName(path)} is up to date");
      });
   }

   /// <summary>Works with a file; the status bar says what failed.</summary>
   private bool report(string what, Action work)
   {
      try
      {
         work();
         return true;
      }
      catch (Exception e) when (e is DocumentError or IOException or UnauthorizedAccessException or
                                     System.Text.Json.JsonException)
      {
         say($"{what}: {e.Message}");
         return false;
      }
   }

   private void simulate()
   {
      steps = [];
      (animation, command) = (Math.Clamp(animation, 0, Math.Max(0, animations.Count - 1)),
                              Math.Clamp(command, 0, Math.Max(0, commands.Count - 1)));

      if (current is not null)
      {
         report("Preview", () => steps = AffineRun.of(commands.Select(AffineAnimations.compile).ToList(), step_count));
      }

      bar.set_range(1, Math.Max(1, steps.Count));
   }

   private void choose(int animation, int command)
   {
      (this.animation, this.command) = (animation, command);
      simulate();
      refresh();
   }

   // -- edits -------------------------------------------------------------------------------------------------------

   private bool change(string label, Action<JsonArray> edits)
   {
      return affine is Document file && attempt(() => file.edit(label, () => edits(file.data.array_or_new("anims"))));
   }

   private bool change_commands(string label, Action<JsonArray> edits)
   {
      return change(label, all => edits(((JsonObject)all[animation]!).array_or_new("cmds")));
   }

   private void add_animation()
   {
      HashSet<string?> taken = animations.objects().Select(a => a.text("name")).ToHashSet();
      string name = Enumerable.Range(1, taken.Count + 1).Select(n => n == 1 ? NEW_NAME : $"{NEW_NAME}{n}")
                              .First(n => !taken.Contains(n));
      int at = Math.Min(animation + 1, animations.Count);

      if (change("Add affine animation", all => all.Insert(at, new JsonObject
          {
             ["name"] = name, ["cmds"] = new JsonArray([AffineAnimations.new_command("end")]),
          })))
      {
         choose(at, 0);
      }
   }

   private void remove_animation()
   {
      if (current is null)
      {
         say("Remove: no animation is chosen");
         return;
      }

      change("Remove affine animation", all => all.RemoveAt(animation));
   }

   private void rename(string text)
   {
      string name = text.Trim();

      if (current is null || name == current.text("name"))
      {
         return;
      }

      change("Rename affine animation", all =>
      {
         if (all.objects().Any(a => a.text("name") == name))
         {
            throw new DocumentError($"an animation is called {JsonText.repr(name)} already");
         }

         ((JsonObject)all[animation]!)["name"] = name;
      });
   }

   private void add_command()
   {
      if (current is null)
      {
         say("Add command: no animation is chosen");
         return;
      }

      int at = Math.Min(command + 1, commands.Count);

      if (change_commands($"Add {added_kind}", all => all.Insert(at, AffineAnimations.new_command(added_kind))))
      {
         choose(animation, at);
      }
   }

   private void remove_command()
   {
      if (commands.Count == 0)
      {
         say("Remove command: no command is chosen");
         return;
      }

      change_commands("Remove command", all => all.RemoveAt(command));
   }

   private void move_command(int delta)
   {
      int to = command + delta;

      if (commands.Count == 0)
      {
         say("Move command: no command is chosen");
      }
      else if (to >= 0 && to < commands.Count &&
               change_commands("Move command", all => (all[command], all[to]) = (all[to], all[command])))
      {
         choose(animation, to);
      }
   }

   private void set_cell(int row, int column, string text)
   {
      if (column == 0)
      {
         if (text != (commands[row] as JsonObject)?.text("op"))
         {
            change_commands($"Make command {text}", all => all[row] = AffineAnimations.new_command(text));
         }

         return;
      }

      JsonObject entry = (JsonObject)commands[row]!;
      string field = AffineAnimations.fields_of(entry.text("op"))[column - 1];

      if (AnimAssembler.parse_number(text) is not BigInteger number)
      {
         refresh();
         say($"{field}: {JsonText.repr(text)} is not a number");
         return;
      }

      change_commands($"Set {field}", all =>
      {
         JsonObject changed = JsonValues.copy_object(entry);
         changed[field] = number >= long.MinValue && number <= long.MaxValue ? (long)number : number;
         AffineAnimations.compile(changed);
         all[row] = changed;
      });
   }
}
