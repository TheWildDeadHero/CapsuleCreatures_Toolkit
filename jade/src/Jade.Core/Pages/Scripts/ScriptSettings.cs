using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Scripts;

namespace Jade.Core.Pages.Scripts;

/// <summary>The scripts manifest's build settings, beside the sources.</summary>
/// <param name="page">The Scripts page.</param>
internal sealed class ScriptSettings(ScriptsPage page) : Panel
{
   private static readonly Dictionary<string, (string label, string tip)> switches = new()
   {
      ["resume"] = ("After a wait", "same_frame: the instruction after a wait runs in the frame the wait ends; " +
                                    "next_frame: on the next frame (the reference games' script engines)"),
      ["random"] = ("random(n)", "scaled: (r * n) >> 16; modulo: r % n, drawn even for n = 0 (the reference games)"),
      ["vars"] = ("Full-range u8 / u16", "saturate: variables stop at their range's ends; wrap: a u8 0..255 or u16 " +
                                         "0..65535 overflows as the integer type does (a narrower range still " +
                                         "saturates)"),
   };

   public override string id => "settings";

   public override string title => "Settings";

   private JsonObject data => page.project!.manifest.data;

   public override Node view()
   {
      if (page.project is null)
      {
         return new Label("No scripts are open.");
      }

      return new Scroll(new Column(
      [
         new Label("Build settings", TextStyle.Heading),
         text_setting("Game", "game", "base", "The build variant: when game(...) blocks for it are compiled in"),
         new TextField("Games", string.Join(", ", (data.array("games") ?? []).OfType<string>()), set_games)
         {
            placeholder = "any", tip = "Comma-separated variants; when game(...) may name only these",
         },
         new NumberField("Stack depth", data.integer("stack_depth", ScriptProject.DEFAULT_STACK_DEPTH), 1,
                         ScriptProject.MAX_STACK_DEPTH, set_depth)
         {
            tip = "Call depth the VM gives scripts; deeper call chains are build errors",
         },
         text_setting("Assets", "assets", "not checked",
                      "The game's asset manifest, relative to scripts.json: text: references are checked", true),
         text_setting("World", "world", "not checked",
                      "The game's world.json, relative to scripts.json: map_scripts names are checked", true),
         new NumberField("Object base", data.integer("object_base", 0), 0, ScriptProject.MAX_OBJECT_BASE,
                         value => change("object_base", value == 0 ? null : (long)value,
                                         value == data.integer("object_base", 0)))
         {
            tip = "Local IDs count from this (an imported game's numbering: object_base)",
         },
         new Check("Warn about unused flags and variables", data.get("warn_unused") is not false,
                   on => change("warn_unused", on ? null : false, on == data.get("warn_unused") is not false)),
         glitch_list(),
         new Label("Script VM (how the original game's script engine ran)", TextStyle.Heading),
         .. ScriptProject.vm_options.Select(switch_choice),
         new Label("Tools", TextStyle.Heading),
         new Button("Declare flag or variable...", () => attempt(page.ask_declaration))
         {
            tip = "Add a declaration to a source", enabled = page.source is not null,
         },
         new Button("Rename...", () => attempt(page.ask_rename))
         {
            tip = "Rename the selected declaration everywhere",
         },
         new Button("Add source...", () => attempt(page.ask_source)) { tip = "Add a .cscript file to the manifest" },
         new Label(page.summary),
      ]));
   }

   private TextField text_setting(string label, string key, string placeholder, string tip, bool is_file = false)
   {
      string now = data.text(key) ?? "";
      return new TextField(label, now, text => attempt(() =>
      {
         string wanted = is_file ? relative(text.Trim()) : text.Trim();
         set(key, wanted.Length > 0 ? wanted : null, wanted == now);
      }))
      {
         placeholder = placeholder, tip = tip,
      };
   }

   private EntryList? glitch_list()
   {
      if (data.child("glitches") is not JsonObject { Count: > 0 } glitches)
      {
         return null;
      }

      return new EntryList(glitches.Select(glitch => new ListEntry(glitch.Key, glitch.Key)
                           {
                              ticked = glitch.Value is true,
                           }).ToList(), null, _ => { })
      {
         key = "glitches", tip = "when glitch(\"id\") blocks: checked compiles the glitch, unchecked the fix",
         tick = (glitch, is_on) =>
         {
            JsonObject changed = JsonValues.copy_object(glitches);
            changed[glitch] = is_on;
            change("glitches", changed);
         },
      };
   }

   private Choice switch_choice(KeyValuePair<string, IReadOnlyList<string>> option)
   {
      (string label, string tip) = switches.GetValueOrDefault(option.Key, (option.Key, ""));
      string now = data.child("vm")?.text(option.Key) ?? option.Value[0];
      return Choice.of(label, option.Value, now, picked =>
      {
         // Only what differs from the engine's own behaviour is written.
         JsonObject wanted = [];

         foreach ((string name, IReadOnlyList<string> values) in ScriptProject.vm_options)
         {
            string value = name == option.Key ? picked : data.child("vm")?.text(name) ?? values[0];

            if (value != values[0])
            {
               wanted[name] = value;
            }
         }

         change("vm", wanted.Count > 0 ? wanted : null, picked == now);
      }) with { tip = tip };
   }

   private void set_games(string text)
   {
      JsonArray games = new(text.Split(',', StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries));
      change("games", games.Count > 0 ? games : null, JsonValues.same(games, data.array("games") ?? []));
   }

   private void set_depth(double value)
   {
      // The default is not written into a manifest that leaves it out.
      change("stack_depth", (long)value, (long)value == data.integer("stack_depth", ScriptProject.DEFAULT_STACK_DEPTH));
   }

   private void change(string key, object? value, bool is_same = false) => attempt(() => set(key, value, is_same));

   private void set(string key, object? value, bool is_same)
   {
      if (!is_same)
      {
         page.project!.set_setting(key, value);
      }
   }

   private string relative(string path)
   {
      return path.Length > 0 && Manifests.is_absolute(path) ? PathText.relative(path, page.project!.folder)
         : PathText.unified(path);
   }
}
