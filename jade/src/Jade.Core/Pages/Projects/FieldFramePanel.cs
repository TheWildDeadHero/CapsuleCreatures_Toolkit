using System.Globalization;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Fields;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Projects;

/// <summary>The Field frame tab: what the field runner does each frame, in which order.</summary>
/// <param name="page">The page it is on.</param>
/// <param name="project">The game's project manifest, or null while none is open.</param>
public sealed partial class FieldFramePanel(StudioPage page, Func<Document?> project) : PagePanel
{
   private const string FRAME_TAB = "frame";
   private const string FADE_TAB = "fade";
   private const string WARP_TAB = "warp";
   private const string STEPS_TAB = "steps";
   private const string THE_FRAME = "the frame";

   private static readonly Tab[] tabs =
      [new(FRAME_TAB, "Frame"), new(FADE_TAB, "Fade"), new(WARP_TAB, "Warp"), new(STEPS_TAB, "Steps")];
   private static readonly string[] conditions =
      [.. FieldProfile.conditions, .. FieldProfile.conditions.Select(c => FieldProfile.NOT + c)];

   private Document? opened_for;
   private string shown_tab = FRAME_TAB;
   private string? part;
   private IReadOnlyList<int> at = [];
   private string stage = FieldProfile.stages.Order(StringComparer.Ordinal).First();
   private string hook_name = "";
   private string condition = conditions[0];
   private string? picked_part;
   private string part_name = "";

   /// <inheritdoc/>
   public override string id => "field_frame";

   /// <inheritdoc/>
   public override string title => "Field frame";

   /// <inheritdoc/>
   public override Document? undo_document => document;

   /// <summary>The game's own profile, or null while it uses the engine's.</summary>
   public Document? document { get; private set; }

   /// <summary>Forgets the open profile.</summary>
   public void close()
   {
      document = null;
      opened_for = null;
      part = null;
      at = [];
   }

   /// <inheritdoc/>
   public override Node view()
   {
      string? why = open();
      JsonObject? shown = document?.data;

      try
      {
         shown ??= FieldProfileFile.engine_default();
      }
      catch (DocumentError e)
      {
         why = $"{why}\n{e.Message}";
      }

      string heading = document is null
         ? $"{why}\nShown: the engine's default (read only)."
         : Path.GetFileName(document.path) + (document.dirty ? " *" : "");
      return new Column(
         new Row(new Label(heading) { key = "heading", weight = 1 },
                 project() is Document manifest && !FieldProfileFile.is_named(manifest)
                    ? new Button("Give the game its own profile", () => attempt(create))
                    {
                       tip = "Write the engine's default to reference/field.json and name it in the project",
                    }
                    : null),
         shown is null ? null : new Tabs(tabs, shown_tab, show_tab, content(shown)) { key = "pages", weight = 1 },
         verdict(shown));
   }

   private static Label verdict(JsonObject? shown)
   {
      return shown is null ? new Label("The build refuses it: no profile to check", TextStyle.Error) { key = "check" }
         : FieldProfileFile.problem(shown) is string problem
            ? new Label($"The build refuses it: {problem}", TextStyle.Error) { key = "check" }
            : new Label("The build accepts it.") { key = "check" };
   }

   private Node content(JsonObject shown)
   {
      return shown_tab switch
      {
         FADE_TAB => new Scroll(fade_tab(shown)),
         WARP_TAB => new Scroll(warp_tab(shown)),
         STEPS_TAB => steps_tab(shown),
         _ => frame_tab(shown),
      };
   }

   private void show_tab(string id)
   {
      shown_tab = id;
      refresh();
   }

   // -- the profile -----------------------------------------------------------------------------------------------

   /// <summary>Opens the game's profile if it isn't open yet.</summary>
   /// <returns>Why there is none, or null.</returns>
   private string? open()
   {
      if (project() is not Document manifest)
      {
         close();
         return "No project open.";
      }

      if (opened_for == manifest && document is not null)
      {
         return null;
      }

      try
      {
         document = FieldProfileFile.open(manifest, page.workspace, page);
         opened_for = manifest;
         return document is null ? "The game names no field profile: the engine's default runs." : null;
      }
      catch (DocumentError e)
      {
         document = null;
         return e.Message;
      }
   }

   private void create()
   {
      if (project() is Document manifest)
      {
         FieldProfileFile.create(manifest);
         opened_for = null;
      }
   }

   private bool edit(string label, Action<JsonObject> change)
   {
      if (document is not Document profile)
      {
         say($"{label}: give the game its own profile first");
         return false;
      }

      return attempt(() => profile.edit(label, () => change(profile.data)));
   }

   /// <summary>Edits the frame and selects what the edit gives.</summary>
   private void edit_frame(string label, Func<JsonObject, IReadOnlyList<int>> change)
   {
      IReadOnlyList<int> selected = at;

      if (edit(label, data => selected = change(data)))
      {
         at = selected;
         refresh();
      }
   }

   // -- the frame -------------------------------------------------------------------------------------------------

   private Column frame_tab(JsonObject shown)
   {
      bool is_own = document is not null;
      List<string> parts = FieldFrame.parts(shown);
      part = part is not null && parts.Contains(part) ? part : null;
      picked_part = picked_part is not null && parts.Contains(picked_part) ? picked_part : parts.FirstOrDefault();
      List<FrameLine> lines = FieldFrame.lines(shown, part);
      at = lines.Any(line => line.path.SequenceEqual(at)) ? at : [];
      return new Column(
         new Row(new Choice("Edit:", [THE_FRAME, .. parts.Select(p => $"part {p}")],
                            part is null ? 0 : parts.IndexOf(part) + 1,
                            i =>
                            {
                               (part, at) = (i > 0 ? parts[i - 1] : null, []);
                               refresh();
                            }) { weight = 1 },
                 new TextField(null, part_name, text => part_name = text)
                 {
                    key = "part name", placeholder = "new part's name", live = true, enabled = is_own,
                 },
                 new Button("New part", add_part)
                 {
                    tip = "A list of items the frame runs with a part item, and the game's host may run on its own",
                 },
                 new Button("Remove part", remove_part) { tip = "The part edited (the frame must not run it)" }),
         new Label(part is null ? "Frame" : $"Part {part}"),
         new EntryList(entries(lines, 0, []), path_id(at), id =>
         {
            at = path_of(id);
            refresh();
         })
         {
            key = "frame", weight = 1,
         },
         new Column(add_row(parts), choice_row(), new Row(
            new Button("Up", () => edit_frame("Move", data => FieldFrame.move(data, at, -1, part))),
            new Button("Down", () => edit_frame("Move", data => FieldFrame.move(data, at, 1, part))),
            new Button("Remove", () => edit_frame("Remove", data =>
            {
               FieldFrame.remove(data, at, part);
               return [.. at.SkipLast(1)];
            }))))
         {
            enabled = is_own,
         },
         new TextField("Walker's input (intent hook)", FieldProfileEdits.intent(shown) ?? "", text => edit(
            "Intent hook", data => FieldProfileEdits.set_intent(data, text.Trim())))
         {
            key = "intent", placeholder = "none: update()'s input", enabled = is_own,
         });
   }

   private Row add_row(List<string> parts)
   {
      return new Row(
         Choice.of(null, FieldProfile.stages.Order(StringComparer.Ordinal).ToList(), stage, name =>
         {
            stage = name;
            refresh();
         }) with
         {
            key = "stage",
         },
         new Button("Add stage", () => insert(stage))
         {
            tip = "After the selected item, or at the end of the selected branch",
         },
         new TextField(null, hook_name, text => hook_name = text) { key = "hook", placeholder = "hook name",
                                                                   live = true },
         new Button("Add hook", add_hook) { tip = "A function of the game's (a link error if it does not define it)" },
         new Button("Add end", () => insert(FieldProfile.END)) { tip = "The frame ends here" },
         Choice.of(null, parts, picked_part, name =>
         {
            picked_part = name;
            refresh();
         }) with
         {
            key = "part",
         },
         new Button("Run part", run_part) { tip = "An item running the chosen part" })
      {
         wraps = true,
      };
   }

   private Row choice_row()
   {
      return new Row(
         new TextField("Condition", condition, text => condition = text.Trim())
         {
            weight = 1, suggestions = conditions, live = true,
            tip = "An engine condition, \"!\" before one to negate it, or hook_if:NAME (a game function answering " +
                  "true " +
                  "or false)",
         },
         new Button("Add choice", () => edit_frame("Add choice", data => FieldFrame.insert(
            data, at, FieldFrame.new_choice(condition), part))) { tip = "A choice with one branch" },
         new Button("Add branch",
                    () => edit_frame("Add branch", data => FieldFrame.add_branch(data, at, condition, part)))
         {
            tip = "A when branch, before an else",
         },
         new Button("Add else", () => edit_frame("Add branch", data => FieldFrame.add_branch(data, at, null, part)))
         {
            tip = "The last branch",
         },
         new Button("Set condition", () => edit("Set condition", data => FieldFrame.set_condition(
            data, at, condition, part))) { tip = "The selected branch's" })
      {
         wraps = true,
      };
   }

   /// <summary>The lines under a path, each with those under it.</summary>
   private static List<ListEntry> entries(List<FrameLine> lines, int depth, IReadOnlyList<int> above)
   {
      return lines.Where(line => line.depth == depth && line.path.Take(depth).SequenceEqual(above))
                  .Select(line => new ListEntry(path_id(line.path), line.text)
                  {
                     entries = entries(lines, depth + 1, line.path),
                  }).ToList();
   }

   private static string path_id(IReadOnlyList<int> path) => string.Join('.', path);

   private static int[] path_of(string id)
   {
      return id.Split('.', StringSplitOptions.RemoveEmptyEntries)
               .Select(i => int.Parse(i, CultureInfo.InvariantCulture)).ToArray();
   }

   private void insert(string item) => edit_frame($"Add {item}", data => FieldFrame.insert(data, at, item, part));

   private void add_hook()
   {
      if (hook_name.Trim() is { Length: > 0 } name)
      {
         insert(FieldProfile.HOOK + name);
      }
      else
      {
         say("Add hook: name it first");
      }
   }

   private void run_part()
   {
      if (picked_part is string name)
      {
         insert(FieldProfile.PART + name);
      }
      else
      {
         say("Run part: add a part first");
      }
   }

   private void add_part()
   {
      string name = part_name.Trim();

      if (edit("New part", data => FieldFrame.add_part(data, name)))
      {
         (part, part_name, at) = (name, "", []);
         refresh();
      }
   }

   private void remove_part()
   {
      if (part is string name)
      {
         edit($"Remove part {name}", data => FieldFrame.remove_part(data, name));
      }
      else
      {
         say("Remove part: choose a part to edit first");
      }
   }
}
