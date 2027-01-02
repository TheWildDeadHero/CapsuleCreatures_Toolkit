using Jade.Core.Builds;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Packages;
using Xunit;

namespace Jade.Core.Tests;

public sealed class TargetPackageTests
{
   [Fact]
   public void this_computer_comes_first()
   {
      string system = OperatingSystem.IsWindows() ? "Windows" : OperatingSystem.IsMacOS() ? "macOS" : "Linux";
      Assert.Equal(("desktop", $"This PC ({system})", true),
                   (BuildTarget.all[0].id, BuildTarget.all[0].title, BuildTarget.all[0].is_native));
      string[] others = OperatingSystem.IsWindows() ? ["gba"] : ["gba", "dreamcast"];
      Assert.Equal(others, BuildTarget.all.Skip(1).Select(target => target.id));
      Assert.Equal("gba-debug", BuildTarget.all[1].preset_of(true));
   }

   [Fact]
   public void limits_come_from_the_packages()
   {
      Assert.Equal(10, PlatformLimits.of(null).max_stats);
      Assert.Equal(PlatformLimits.of("gba"), PlatformLimits.of(null));
      Assert.Equal(512, PlatformLimits.of("desktop").max_contacts);

      // No package describes the engine's own test build; it holds as much as a PC.
      Assert.False(TargetPackages.has("headless"));
      Assert.Equal(PlatformLimits.of("headless"), PlatformLimits.of("desktop"));
      Assert.Throws<ManifestError>(() => PlatformLimits.of("toaster"));
   }

   [Fact]
   public void a_package_keeps_what_it_says_over_the_one_it_extends()
   {
      TargetPackage lower = new((JsonObject)JsonText.parse("""
         {"id": "base", "kind": "base", "order": 1, "platform": "desktop", "limits": {"max_stats": 32, "max_boxes": 4}}
         """)!);
      TargetPackage whole = new TargetPackage((JsonObject)JsonText.parse("""
         {"id": "mine", "kind": "game", "limits": {"max_stats": 9}}
         """)!).extending(lower);
      Assert.Equal(("mine", "desktop", 9L, 4L), (whole.id, whole.platform, whole.limits.integer("max_stats", 0),
                                                whole.limits.integer("max_boxes", 0)));
      Assert.NotEqual(1, whole.order);
   }

   [Fact]
   public void a_game_goes_where_the_emulator_wants_it()
   {
      Assert.Equal(["emu", "-f", "game.gba"], new GameStarter(["emu", "-f"]).starting("game.gba"));
      Assert.Equal(["emu", "--rom=game.gba", "-x"],
                   new GameStarter(["emu"], ["--rom={file}", "-x"]).starting("game.gba"));
   }
}
