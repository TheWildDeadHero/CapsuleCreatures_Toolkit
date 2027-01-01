namespace Jade.Core.Pages;

/// <summary>The Studio's pages.</summary>
public static class StudioPages
{
   /// <summary>Makes every page, in the order of the page list.</summary>
   public static IReadOnlyList<StudioPage> create()
   {
      return
      [
         new WorldPage(),
         new AssetsPage(),
         new Scripts.ScriptsPage(),
         new BattlePage(),
         new Projects.ProjectPage(),
         new AudioPage(),
      ];
   }
}
