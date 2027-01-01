using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Pages.Scripts;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

public sealed class ScriptsPageTests : IDisposable
{
   private const string MAIN = """
      flag seen;
      var berries : u8;

      script greet {
          if !flag(seen) {
              msgbox "Hi {player}";
              set flag(seen);
          }
          call thank;
      }

      script thank {
          close_msg;
      }

      """;

   private readonly string folder = Directory.CreateTempSubdirectory("jade-scripts-").FullName;
   private readonly SilentHost host = new();
   private readonly ScriptsPage page = new();

   public ScriptsPageTests()
   {
      File.WriteAllText(path("scripts.json"), """
         {"schema": "capsule.scripts/1", "sources": ["main.cscript"], "placeholders": {"player": {"name": 7}}}
         """);
      File.WriteAllText(path("main.cscript"), MAIN);
      page.host = host;
      workspace.changed += page.documents_changed;
   }

   public void Dispose() => Directory.Delete(folder, true);

   private Workspace workspace => page.workspace;

   private CodeField code => page.view().all().OfType<CodeField>().Single();

   private Table problems => page.view().find<Table>("problems");

   private string path(string file) => Path.GetFullPath(Path.Combine(folder, file));

   private void open() => page.open(path("scripts.json"));

   private MenuEntry command(string label) => page.menus[0].entries.First(entry => entry.label == label);

   [EngineFact]
   public void opening_shows_the_outline_and_the_source()
   {
      open();
      EntryList outline = page.view().find<EntryList>("outline");
      Assert.Equal("2", outline.entries.First(entry => entry.id == "script").detail);
      Assert.Equal(MAIN, code.text);
      Assert.Contains("2 scripts", page.summary);
      Assert.Contains(problems.rows, row => row[2].text.Contains("berries"));
      outline.activate!("script:thank");
      Assert.Equal(12, code.goto_line);
   }

   [EngineFact]
   public void typing_checks_again_marks_the_source_and_undoes()
   {
      open();
      code.commit(MAIN.Replace("call thank;", "call thanks;"));
      Assert.Contains(problems.rows, row => row[0].text == "error" && row[1].text == "main.cscript:9");
      Assert.Contains(code.color(code.text), span => span.kind == SpanKind.Error);
      Assert.Contains("thanks", code.help!(code.text, code.text.IndexOf("thanks", StringComparison.Ordinal)));
      Assert.True(page.dirty);
      page.undo();
      Assert.Equal(MAIN, code.text);
      Assert.DoesNotContain(problems.rows, row => row[0].text == "error");
   }

   [EngineFact]
   public void completion_offers_the_declared_names()
   {
      open();
      string typed = MAIN + "script more {\n    call th";
      (int start, IReadOnlyList<string> words) = code.complete!(typed, typed.Length);
      Assert.Equal(typed.Length - 2, start);
      Assert.Equal(["thank"], words);
   }

   [EngineFact]
   public void a_declaration_is_added_and_a_name_renamed_everywhere()
   {
      open();
      host.answer((Action<Panel>)(form =>
      {
         form.view().find<TextField>("Name").commit("fresh");
         form.view().find<Choice>("Kind").select(1);
         form.view().find<Check>("Range").set(true);
         form.view().find<NumberField>("highest").commit(9);
      }));
      command("Declare flag or variable...").click!();
      Assert.EndsWith("var fresh : u8 permanent 0..9;\n", code.text);

      page.view().find<EntryList>("outline").select("script:thank");
      host.answer("thank_you");
      command("Rename...").click!();
      Assert.Contains("call thank_you;", code.text);
      Assert.Contains("script thank_you {", code.text);
   }

   [EngineFact]
   public void sources_are_saved_as_text_and_the_manifest_as_the_engine_writes_it()
   {
      open();
      host.answer(path("more.cscript"));
      command("Add source...").click!();
      Assert.Equal("more.cscript", page.source);
      page.view().find<NumberField>("Stack depth").commit(5);
      page.save();
      Assert.False(page.dirty);
      Assert.Equal("// more: scripts, flags and variables.\n", File.ReadAllText(path("more.cscript")));
      string written = File.ReadAllText(path("scripts.json"));
      Assert.Contains("  \"stack_depth\": 5\n", written);
      Assert.Equal(new JsonArray { "main.cscript", "more.cscript" },
                   ((JsonObject)JsonText.parse(written)!).array("sources"));
   }

   [EngineFact]
   public void an_added_source_that_is_undone_leaves_nothing_unsaved_behind()
   {
      open();
      page.project!.add_source("more.cscript");
      Assert.Equal(2, workspace.unsaved.Count);
      page.project.manifest.undo();
      Assert.Equal(["scripts.json"], workspace.unsaved.Select(document => Path.GetFileName(document.path)));
      page.project.manifest.redo();
      Assert.Contains("scripts, flags", page.project.text_of("more.cscript"));
   }

   [EngineFact]
   public void a_placeholder_in_use_is_not_removed_but_renamed_in_the_texts()
   {
      open();
      string? said = null;
      page.status += message => said = message;
      page.show_side("placeholders");
      page.view().find<Table>("placeholders").select!(0, 0);
      page.view().press("Remove");
      Assert.Equal("{player} is still used: main.cscript line 6", said);
      page.view().find<Table>("placeholders").commit!(0, 0, "hero");
      Assert.Contains("\"Hi {hero}\"", code.text);
      page.undo();
      Assert.Contains("\"Hi {player}\"", code.text);
   }

   [EngineFact]
   public void settings_are_written_only_when_they_differ()
   {
      open();
      page.view().find<TextField>("Game").commit("");
      page.view().find<Choice>("Full-range u8 / u16").select(0);
      Assert.False(page.dirty);
      page.view().find<Choice>("Full-range u8 / u16").select(1);
      Assert.Equal("wrap", page.project!.manifest.data.child("vm")!.text("vars"));
      page.view().find<Choice>("Full-range u8 / u16").select(0);
      Assert.False(page.project.manifest.data.ContainsKey("vm"));
   }
}
