using Jade.Core.Engine;
using Jade.Core.Pages;
using Jade.Core.Pages.Native;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>The system's own view of the Studio: how pages are taken apart, and the way from place to place.</summary>
[Collection(SharedSettings.NAME)]
public sealed class NativeViewTests : IDisposable
{
   private const string APPLICATION = "test";

   private readonly TestWorld files = new();
   private readonly UserSettings settings;
   private readonly Studio studio;

   public NativeViewTests()
   {
      settings = new UserSettings(files.path("settings.json"));
      studio = new Studio(settings) { host = new SilentHost() };
      Directory.CreateDirectory(files.path("reference"));
      File.WriteAllText(files.path("reference/project.json"),
                        """{"schema": "capsule.project/1", "name": "Test game", "maps": "world.json"}""");
   }

   public void Dispose() => files.Dispose();

   private async Task open() => Assert.True(await studio.open(files.path("reference/project.json")));

   private static Button button(string label, Action? click = null) => new(label, click ?? (() => { }));

   private static EntryList list(string key) => new([], null, _ => { }) { key = key, weight = 1 };

   /// <summary>Every node of a page, with the actions of its lists.</summary>
   private static IEnumerable<Node> everything(PageLayout layout)
   {
      foreach (Node node in layout.tools.Concat(layout.panes.Select(pane => pane.content)).Append(layout.main)
                                  .Concat(layout.foot).SelectMany(NodeSearch.all))
      {
         yield return node;

         foreach (ListAction action in (node as EntryList)?.actions ?? (node as Table)?.actions ?? [])
         {
            yield return action.button;
         }
      }
   }

   /// <summary>What the user can read or use in some nodes, in an order that doesn't depend on the layout.</summary>
   private static List<string> controls_of(IEnumerable<Node> nodes)
   {
      return nodes.Where(node => node is not (Column or Row or Split or Scroll or Group or Label or Embedded))
                  .Select(node => $"{node.GetType().Name} {node.key} {NodeSearch.label_of(node)}")
                  .Order(StringComparer.Ordinal).ToList();
   }

   [Fact]
   public void the_choice_is_remembered_by_application()
   {
      Assert.Null(StudioViews.chosen(settings, APPLICATION));
      StudioViews.choose(settings, APPLICATION, StudioView.Python);
      UserSettings again = new(files.path("settings.json"));
      Assert.Equal(StudioView.Python, StudioViews.chosen(again, APPLICATION));
      Assert.Null(StudioViews.chosen(again, "other"));
   }

   [Theory]
   [InlineData("Rename...", ActionRole.Rename)]
   [InlineData("...", ActionRole.Browse)]
   [InlineData("-", ActionRole.Remove)]
   [InlineData("Add a thing", ActionRole.None)]
   public void a_text_tells_what_a_button_is_for(string label, ActionRole role)
   {
      Assert.Equal(role, ActionRoles.of(label));
   }

   [Fact]
   public void the_buttons_below_a_list_become_its_actions()
   {
      int added = 0;
      PageLayout layout = PageArranger.arrange(
         new Column(list("names"), new Row(button("Add thing...", () => added++), button("Remove"), button("Check"))),
         "test", "Test");
      EntryList shown = layout.main.find<EntryList>("names");
      Assert.Equal([ActionRole.Add, ActionRole.Remove], shown.actions.Select(action => action.role));
      shown.actions[0].button.click();
      Assert.Equal(1, added);
      Assert.True(layout.main.shows<Button>("Check"));
      Assert.False(layout.main.shows<Button>("Remove"));
   }

   [Fact]
   public void add_stays_with_the_fields_it_reads()
   {
      PageLayout layout = PageArranger.arrange(
         new Column(list("names"), new Row(new TextField("Name", "", _ => { }), button("Add"), button("Remove"))),
         "test", "Test");
      Assert.Equal([ActionRole.Remove], layout.main.find<EntryList>("names").actions.Select(action => action.role));
      Assert.True(layout.main.shows<Button>("Add"));
   }

   [Fact]
   public void the_largest_part_is_the_page_and_the_others_are_panes()
   {
      const double WIDTH = 200;
      PageLayout layout = PageArranger.arrange(
         new Split(true, new Column(new Label("Things (all of them)"), list("things")) { width = WIDTH },
                   new Column(new Row(new Check("Grid", true, _ => { })), list("work"), new Label("Fine.")
                   {
                      key = "problems",
                   }) { weight = 2 },
                   new Group("Chosen", button("Apply")) { weight = 1 }), "test", "Test");
      Assert.Equal([("Things", PaneDock.Start), ("Chosen", PaneDock.End)],
                   layout.panes.Select(pane => (pane.title, pane.dock)));
      Assert.Equal(WIDTH, layout.panes[0].size);
      Assert.Equal("work", layout.main.key);
      Assert.True(Assert.Single(layout.tools).shows<Check>("Grid"));
      Assert.Equal("Fine.", Assert.Single(layout.foot).text);
   }

   [Fact]
   public void parts_of_one_size_stay_beside_each_other()
   {
      PageLayout layout = PageArranger.arrange(new Split(true, list("a"), list("b")), "test", "Test");
      Assert.Empty(layout.panes);
      Assert.IsType<Split>(layout.main);
   }

   [Fact]
   public void without_a_game_there_is_the_start_page()
   {
      Assert.True(studio.is_at_start);
      Assert.Same(studio, studio.front_panel);
      Assert.True(studio.front_layout().main.shows<Button>("Open project..."));
      Assert.False(studio.can_go_back);
      Assert.Equal(["File", "Edit", "View", "Build", "Help"], studio.native_menus.Select(menu => menu.title));
   }

   [Fact]
   public async Task the_way_leads_back_and_forward()
   {
      await open();
      Place start = studio.place;
      Assert.Equal(new Place("world", "map"), start);
      studio.go_to(new Place("world", "levels"));
      studio.go_to(new Place("project"));
      studio.go_back();
      Assert.Equal(new Place("world", "levels"), studio.place);
      Assert.Equal("Levels", studio.place_title);
      studio.go_back();
      Assert.Equal(start, studio.place);
      Assert.False(studio.can_go_back);
      studio.go_forward();
      Assert.Equal(new Place("world", "levels"), studio.place);

      // Going on from here forgets the place after it.
      studio.go_to(new Place("world", "regions"));
      Assert.False(studio.can_go_forward);
   }

   [Fact]
   public async Task the_search_finds_pages_and_commands()
   {
      await open();
      Finding levels = studio.find("lev")[0];
      Assert.Equal(("Levels", "World"), (levels.title, levels.place));
      levels.run();
      Assert.Equal(new Place("world", "levels"), studio.place);
      Assert.Contains(studio.find("open project"), found => found is { place: "File menu", shortcut: "Ctrl+O" });
      Assert.Empty(studio.find("  "));
      Assert.Empty(studio.find("no such thing"));
   }

   [Fact]
   public void the_settings_are_in_the_python_layouts_menu_where_they_are_offered()
   {
      bool has_settings() => studio.menus[0].entries.Any(entry => entry.label == "Settings...");
      Assert.False(has_settings());
      bool is_asked = false;
      studio.settings_asked += () => is_asked = true;
      Assert.True(has_settings());
      studio.menus[0].entries.First(entry => entry.label == "Settings...").click!();
      Assert.True(is_asked);
   }

   /// <summary>Nothing gets lost: each page has the same controls in both views.</summary>
   [EngineFact]
   public async Task every_page_keeps_its_controls()
   {
      string[] games = ["apps/sandbox_map", "apps/starter_battle", "apps/sandbox_audio", "apps/sandbox_screen"];
      List<string> problems = [];
      int panes = 0;

      foreach (string game in games)
      {
         string path = Path.Combine(EngineFolder.required, game, "reference/project.json");

         if (!File.Exists(path))
         {
            continue;
         }

         Assert.True(await studio.open(path));

         foreach (StudioPage page in studio.pages)
         {
            foreach (string? part in page.parts.Count == 0 ? [null] : page.parts.Select(part => (string?)part.id))
            {
               studio.go_to(new Place(page.id, part));
               PageLayout layout = studio.front_layout();
               panes += layout.panes.Count;
               List<string> own = controls_of(studio.front_panel.view().all());
               List<string> native = controls_of(everything(layout));

               if (page.file is not null && !own.SequenceEqual(native))
               {
                  problems.Add($"{game} {page.id}/{part}: lost {string.Join(", ", own.Except(native))}; " +
                               $"new {string.Join(", ", native.Except(own))}");
               }

               problems.AddRange(layout.panes.Where(pane => pane.title.Length == 0)
                                       .Select(pane => $"{game}: pane {pane.id} has no title"));
            }
         }
      }

      Assert.True(problems.Count == 0, string.Join('\n', problems));
      Assert.True(panes > 0);
   }
}
