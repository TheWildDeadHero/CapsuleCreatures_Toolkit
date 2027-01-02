using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Pages;
using Jade.Core.Pages.Builds;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>A test that needs CMake and a C++ compiler.</summary>
public sealed class CompilerFactAttribute : FactAttribute
{
   public CompilerFactAttribute()
   {
      if (Programs.find("cmake") is null || Programs.find("c++") is null)
      {
         Skip = "needs CMake and a C++ compiler";
      }
   }
}

[Collection(SharedSettings.NAME)]
public sealed class BuildPanelTests : IDisposable
{
   private readonly string folder = Directory.CreateTempSubdirectory("jade-build-").FullName;
   private readonly SilentHost host = new();
   private readonly UserSettings settings = new();
   private readonly Document project;
   private readonly BuildPanel panel;

   public BuildPanelTests()
   {
      Directory.CreateDirectory(Path.Combine(folder, "reference"));
      File.WriteAllText(Path.Combine(folder, "reference", "project.json"), """
         {"schema": "capsule.project/1", "name": "test"}
         """);
      project = ProjectManifest.open(Path.Combine(folder, "reference", "project.json"));
      panel = new BuildPanel(settings, () => project, () => true) { host = host };
   }

   public void Dispose()
   {
      panel.stop_build();
      EngineFolder.use(null);
      Directory.Delete(folder, true);
   }

   private string log => panel.view().find<CodeField>("log").text;

   private static MenuEntry entry_of(IReadOnlyList<MenuEntry> entries, string label)
   {
      return entries.First(entry => entry.label == label);
   }

   [Fact]
   public void choices_are_remembered_for_the_game()
   {
      Assert.True(entry_of(panel.menu().entries, "Target").entries[0].ticked);
      entry_of(entry_of(panel.menu().entries, "Target").entries, "Game Boy Advance").click!();
      Assert.Contains("debug preset for Game Boy Advance", panel.buttons().find<Button>("Start").tip);
      entry_of(entry_of(panel.menu().entries, "Build type").entries, "Release build").click!();
      Assert.Contains("release preset for Game Boy Advance", panel.buttons().find<Button>("Start").tip);

      BuildControls again = new BuildPanel(settings, () => project, () => true) { host = host }.controls();
      Assert.Equal("Release build", again.type.options[again.type.selected]);
      Assert.Equal("Game Boy Advance", again.target.options[again.target.selected]);
   }

   [Fact]
   public void only_a_release_build_is_offered_for_all_targets()
   {
      const string ALL = "All targets";
      Assert.Equal(["Build", "Release build", "Build and test"], panel.controls().type.options);
      Assert.DoesNotContain(ALL, panel.controls().target.options);

      panel.controls().type.select(1);
      Choice targets = panel.controls().target;
      Assert.Equal(ALL, targets.options[^1]);
      targets.select(targets.options.Count - 1);
      Assert.Contains($"for {ALL}", panel.controls().start.tip);

      // Another type goes back to this computer, and a release build to all of them.
      panel.controls().type.select(2);
      Assert.Equal(0, panel.controls().target.selected);
      Assert.DoesNotContain(ALL, panel.controls().target.options);
      panel.controls().type.select(1);
      Assert.Equal(ALL, panel.controls().target.options[panel.controls().target.selected]);
   }

   [CompilerFact]
   public async Task a_build_that_fails_says_so()
   {
      // An empty folder is no engine: CMake finds no presets in it.
      EngineFolder.use(folder);
      await panel.build();
      Assert.True(panel.is_busy);

      while (panel.is_busy)
      {
         host.timers[^1]();
         await Task.Delay(TimeSpan.FromMilliseconds(5));
      }

      Assert.Contains("error: configuring test", log);
      Assert.Contains("==== Failed: This PC", log);
      Assert.Contains("CMake Error", log);
   }
}
