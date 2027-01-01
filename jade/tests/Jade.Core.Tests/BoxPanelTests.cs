using Jade.Core.Assets;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>The panels of text boxes and menus, without a window and without the engine.</summary>
public sealed class BoxPanelTests : IDisposable
{
   private const string KEY = "text_box:MAIN";

   private readonly TestAssets files = new();

   public void Dispose() => files.Dispose();

   private JsonObject style => files.page.session!.manifest.find_asset(KEY)!;

   private async Task<PagePanel> open_with_style(string panel)
   {
      PagePanel shown = await files.open("text_boxes");
      files.host.answer("MAIN");
      shown.view().press("Add...");
      return panel == shown.id ? shown : await files.open(panel);
   }

   [Fact]
   public async Task a_style_is_added_changed_and_undone()
   {
      PagePanel panel = await open_with_style("text_boxes");
      Assert.NotNull(files.page.session!.manifest.find_asset(KEY));
      panel.view().find<NumberField>("width").commit(12);
      Assert.Equal(12L, style.child("window")!.get("width"));
      files.studio.page.undo();
      Assert.NotEqual(12L, style.child("window")?.get("width"));
   }

   [Fact]
   public async Task a_menu_is_given_tried_and_removed()
   {
      PagePanel panel = await open_with_style("menu_styles");
      Assert.False(panel.view().find<Choice>("Kind").enabled);
      panel.view().press("Give menu");
      Assert.NotNull(style.child("menu"));
      panel.view().find<TextField>("items").commit("A\nB");
      panel.view().press("Set options");
      panel.view().press("Down");
      JsonObject preview = style.child("editor")!.child("menu_preview")!;
      Assert.EndsWith(" down", preview.text("script"));
      Assert.Equal(2, preview.array("items")!.Count);
      panel.view().press("Remove menu");
      Assert.Null(style.child("menu"));
   }
}
