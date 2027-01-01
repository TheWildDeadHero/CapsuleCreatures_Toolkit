using Jade.Core.Assets;
using Jade.Core.Assets.Editors;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

public sealed class AssetPanelTests : IDisposable
{
   private readonly TestAssets files = new();

   private Document manifest => files.page.session!.manifest;

   public void Dispose() => files.Dispose();

   [Fact]
   public async Task a_manifest_opens_and_is_checked()
   {
      await files.open("animation");
      Assert.Equal("5 assets \u00b7 all compile", files.page.summary);
      Assert.Empty(files.host.asked);
   }

   [Fact]
   public async Task steps_change_together()
   {
      SpritePanel panel = (SpritePanel)await files.open("animation");
      EntryList steps = panel.view().find<EntryList>("steps");
      steps.tick!("0", true);
      steps.tick!("1", true);
      Assert.Equal([0, 1], panel.chosen_steps);
      panel.view().find<NumberField>("Selected steps show for (frames)").commit(20);
      panel.view().press("Apply");
      Assert.All(panel.view().find<EntryList>("steps").entries, entry => Assert.StartsWith("20 frames", entry.detail));
      Assert.Equal("Set duration", files.studio.page.undo_label);
      files.studio.page.undo();
      Assert.StartsWith("8 frames", panel.view().find<EntryList>("steps").entries[0].detail);
   }

   [Fact]
   public async Task a_sprite_is_made_from_pictures()
   {
      PagePanel panel = await files.open("animation");
      string[] pictures = [files.picture("walk_10.png", 8, 8, (0, 0, 255)),
                           files.picture("walk_2.png", 8, 8, (255, 0, 0))];
      files.host.answer(pictures).answer(true);
      panel.view().press("From images...");
      JsonObject sprite = manifest.asset("sprite:WALK");
      Assert.Equal(["frames/walk/walk_2.png", "frames/walk/walk_10.png"],
                   sprite.array("frames")!.objects().Select(f => f.text("image")));
      Assert.Equal("sprite:WALK", panel.view().find<EntryList>("sprites").selected);
      Assert.Null(files.page.report_for("sprite:WALK")!.error);
      manifest.save();
      Assert.True(File.Exists(Path.Combine(manifest.folder, sprite.array("frames")!.objects().First().text("image")!)));
   }

   [Fact]
   public async Task a_playing_sprite_stops_with_its_panel()
   {
      SpritePanel panel = (SpritePanel)await files.open("animation");
      panel.view().all().OfType<Embedded>().Single(e => e.key == "player").panel.view().find<Toggle>("play").set(true);
      Assert.Single(files.host.timers);
      files.page.show_panel("text");
      Assert.Empty(files.host.timers);
   }

   [Fact]
   public async Task a_direction_grid_has_a_panel_of_its_own()
   {
      PagePanel panel = await files.open("animation");
      files.host.answer("sprite:NPC");
      panel.view().press("New direction grid...");
      Assert.Contains(panel.view().all(), node => node is Embedded { panel: GridPanel });
   }

   [Fact]
   public async Task texts_are_checked_and_edited()
   {
      PagePanel panel = await files.open("text");
      Assert.Equal(["text:HELLO"], panel.view().find<EntryList>("texts").entries.Select(e => e.text));
      panel.view().all().OfType<CodeField>().Single().commit("Hi \u2603");
      Assert.Equal("Hi \u2603", manifest.asset("text:HELLO").text("text"));
      Assert.Equal(TextStyle.Error, panel.view().find<Label>("checks").style);
      CodeField field = panel.view().all().OfType<CodeField>().Single();
      Assert.Equal(new TextSpan(3, 1, SpanKind.Error), Assert.Single(field.color!(field.text)));
      files.host.answer("text:HELLO");
      panel.view().press("New...");
      Assert.Equal(5, manifest.data.array("assets")!.Count);
   }

   [Fact]
   public async Task credits_pages_move_and_go_through_files()
   {
      PagePanel panel = await files.open("credits");
      panel.view().press("Add page");
      panel.view().find<TextField>("Heading").commit("MUSIC");
      panel.view().press("Up");
      Assert.Equal(["01  MUSIC", "02  STAFF"], panel.view().find<EntryList>("pages").entries.Select(e => e.text));
      files.host.answer(files.path("credits.txt"));
      panel.view().press("Export .txt...");
      Assert.StartsWith("MUSIC\nName\n\nSTAFF\nAnn\nBob", File.ReadAllText(files.path("credits.txt")));
      panel.view().press("Remove");
      files.host.answer(files.path("credits.txt"));
      panel.view().press("Import .txt...");
      Assert.Equal(2, panel.view().find<EntryList>("pages").entries.Count);
   }

   [Fact]
   public async Task a_stroke_on_a_glyph_is_one_edit_of_the_font()
   {
      PagePanel panel = await files.open("fonts");
      Assert.StartsWith("Compiles for the code page", panel.view().find<Label>("verdict").text);
      point(panel, PointerPhase.Press, 0);
      point(panel, PointerPhase.Move, 1);
      point(panel, PointerPhase.Release, 1);
      Document font = Assert.Single(files.page.session!.documents);
      Assert.Equal("11000000", (string)font.data.child("glyphs")!.child("A")!.array("rows")![0]!);
      Assert.Equal("Paint glyph", files.studio.page.undo_label);
      Assert.False(manifest.dirty);
      files.studio.page.undo();
      Assert.Equal("01000000", (string)font.data.child("glyphs")!.child("A")!.array("rows")![0]!);
   }

   [Fact]
   public async Task a_manifest_tells_what_its_languages_lack()
   {
      PagePanel panel = await files.open("manifest");
      Assert.Equal("A build takes en.", panel.view().find<Label>("language verdict").text);
      Assert.Contains("de lacks 1 keys, e.g. text:B", panel.view().find<Label>("reached").text);
      panel.view().press("Check");
      Assert.StartsWith("Compiles: ", panel.view().find<Label>("result").text);
      panel.view().find<EntryList>("includes").select("more.json");
      panel.view().press("remove includes");
      Assert.Empty(panel.view().find<EntryList>("includes").entries);
   }

   private static void point(PagePanel panel, PointerPhase phase, int column)
   {
      const int ZOOM = 16;
      panel.view().find<Canvas>("canvas").pointer!(
         new PointerInput(phase, column * ZOOM + 1, 1, phase != PointerPhase.Release, false, false, false));
   }
}
