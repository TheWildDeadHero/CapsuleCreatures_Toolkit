using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Documents;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Tests;

/// <summary>New battle data in a folder of its own, open on the battle page, with an entry in each list.</summary>
internal sealed class TestBattle : IDisposable
{
   private static readonly (string list, string name)[] entries =
      [("moves", "Hit"), ("moves", "Glare"), ("passives", "Calm"), ("items", "Tonic"), ("species", "Sprig")];

   private readonly string folder = Directory.CreateTempSubdirectory("jade-test-").FullName;

   public TestBattle()
   {
      BattleProject.create(path("battle.json"));
      page = new BattlePage { host = host };
      page.open(path("battle.json"));
      page.panels.ToList().ForEach(one => one.host = host);
      project.edit("Entries", () =>
      {
         foreach ((string list, string name) in entries)
         {
            BattleEntries.add(project, list, name);
         }

         Learnsets.learn(project, "Sprig", 1, "Hit");
      });
   }

   public SilentHost host { get; } = new();

   public BattlePage page { get; }

   public BattleProject project => page.project!;

   public T panel<T>() where T : PagePanel => page.panels.OfType<T>().First();

   public string path(string file) => Path.GetFullPath(Path.Combine(folder, file));

   public void Dispose() => Directory.Delete(folder, true);
}
