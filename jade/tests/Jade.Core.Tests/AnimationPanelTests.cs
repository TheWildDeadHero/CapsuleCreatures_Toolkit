using Jade.Core.Assets.Animation;
using Jade.Core.Assets.Animation.Editors;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

public sealed class AnimationPanelTests : IDisposable
{
   private const string SCRIPT = """
      .symbol template ball 0
      .script show
         create_sprite T:ball 3 [60]
         delay 20
         wait_visual
         end
      """;

   // Every pixel of frame k is k; the check passes.
   private const string VIEWER = """
      #!/bin/sh
      if [ "$1" = "--check" ]; then echo "2 rounds"; exit 0; fi
      : > "$4"
      for frame in $(echo "$2" | tr ',' ' '); do
         printf "$(printf '\\%03o\\000' "$frame")%.0s" $(seq 38400) >> "$4"
      done
      """;

   private readonly TestAssets files = new();

   public void Dispose() => files.Dispose();

   [Fact]
   public async Task a_script_runs_frame_by_frame()
   {
      AnimScriptPanel panel = (AnimScriptPanel)await files.open("anim_script");
      File.WriteAllText(files.path("test.canim"), SCRIPT);
      files.host.answer(files.path("test.canim"));
      panel.view().press("Open bank...");
      Assert.Equal("The engine's check finds no problem.", panel.view().find<Label>("problems").text);
      panel.view().find<Table>("lifetimes").commit!(0, 2, "50");
      Assert.Contains(panel.view().all().OfType<Label>(), l => l.text == "Alive: none");
      panel.view().press(">");
      Assert.Contains(panel.view().all().OfType<Label>(), l => l.text == "Alive: ball");
      Assert.Contains("ends on frame", files.status);
      panel.view().find<Table>("lifetimes").commit!(0, 2, "many");
      Assert.StartsWith("Lifetime of ball: ", files.status);
   }

   [Fact]
   public async Task affine_commands_change_and_can_be_taken_back()
   {
      AffinePanel panel = (AffinePanel)await files.open("anim_affine");
      Table shown() => panel.view().find<Table>("commands");
      int count = shown().rows.Count;
      string before = shown().rows[0][1].text;
      shown().commit!(0, 1, "0x80");
      Assert.Equal("128", shown().rows[0][1].text);
      Assert.Equal("0x0180", panel.view().find<Table>("steps").rows[0][4].text);
      shown().commit!(0, 1, "wide");
      Assert.Contains("'wide' is not a number", files.status);
      files.studio.page.undo();
      Assert.Equal(before, shown().rows[0][1].text);
      panel.view().press("add command");
      Assert.Equal(count + 1, shown().rows.Count);
      Assert.Equal(1, shown().selected_row);
      panel.view().press("add animation");
      panel.view().find<TextField>("name").commit("anim");
      Assert.Equal("anim", panel.view().find<TextField>("name").value);
   }

   [Fact]
   public async Task affine_animations_are_saved_exported_and_opened()
   {
      PagePanel panel = await files.open("anim_affine");
      string path = files.path("ball.affine.json");
      Assert.DoesNotContain(files.page.documents, d => d.schema == AffineAnimations.SCHEMA);
      files.host.answer(path).answer(files.path("ball.h"));
      panel.view().press("Save as...");
      Assert.Equal("ball.affine.json", panel.view().find<Label>("file").text);
      Document file = files.page.documents.Single(d => d.schema == AffineAnimations.SCHEMA);
      Assert.False(file.dirty);
      panel.view().press("Export C++...");
      Assert.Equal("Wrote ball.h", files.status);
      Assert.Contains("ball.affine.json", File.ReadAllText(files.path("ball.h")));
      panel.view().find<TextField>("name").commit("other");
      Assert.True(file.dirty);
      files.studio.save_all();
      Assert.Equal("other", JsonText.load(path).array("anims")!.objects().First().text("name"));
      panel.view().press("New");
      Assert.NotEqual("other", panel.view().find<TextField>("name").value);
      files.host.answer(path);
      panel.view().press("Open...");
      Assert.Equal("other", panel.view().find<TextField>("name").value);
   }

   [Fact]
   public async Task an_effect_shows_its_register_values()
   {
      PagePanel panel = await files.open("anim_scanline");
      Assert.NotEmpty(panel.view().find<Table>("table").rows);
      Assert.NotNull(panel.view().find<Canvas>("picture").paint());
      Assert.NotNull(panel.view().find<Canvas>("plot").paint());
      panel.view().find<NumberField>("First line").commit(160);
      panel.view().find<NumberField>("Line after the last").commit(10);
      Assert.NotEqual("", panel.view().find<Label>("problems").text);
      Assert.Empty(panel.view().find<Table>("table").rows);
   }

   [Fact]
   public async Task the_viewer_draws_the_scenes()
   {
      if (OperatingSystem.IsWindows())
      {
         return;
      }

      string program = files.path("viewer.sh");
      File.WriteAllText(program, VIEWER);
      File.SetUnixFileMode(program, UnixFileMode.UserRead | UnixFileMode.UserWrite | UnixFileMode.UserExecute);
      PagePanel panel = await files.open("anim_scene");
      panel.view().find<TextField>("viewer").commit(program);
      Assert.Equal(8, panel.view().find<Canvas>("picture").paint().rgba[0]);
      panel.view().press("Check");
      Assert.Equal("Passed: 2 rounds", panel.view().find<Label>("report").text);
      panel.view().find<TextField>("viewer").commit(files.path("none"));
      Assert.Equal("Viewer: none: no such program", files.status);
   }
}
