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

   [Fact]
   public void targets_are_remembered_for_the_game()
   {
      MenuEntry target = panel.menu().entries.First(entry => entry.label == "Build target");
      Assert.True(target.entries[0].ticked);
      target.entries.First(entry => entry.label == "Game Boy Advance").click!();
      Assert.Contains("Game Boy Advance (release preset", panel.buttons().find<Button>("Build").tip);
      target.entries.First(entry => entry.label == "Debug preset").click!();
      Assert.Contains("Game Boy Advance (debug preset", panel.buttons().find<Button>("Build").tip);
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
