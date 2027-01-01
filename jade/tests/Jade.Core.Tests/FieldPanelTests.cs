using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Fields;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Pages.Projects;
using Jade.Core.Panels;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>The World page's Field tab and the Project page's Field frame tab.</summary>
public sealed class FieldPanelTests : IDisposable
{
   private const string PROFILE = """
      {"schema": "capsule.field/1",
       "frame": ["script_frame", {"first": [{"when": "transitioning", "do": ["transition"]}]}]}
      """;

   private readonly TestWorld files = new();
   private readonly SilentHost host = new();
   private readonly List<string> said = [];

   public void Dispose() => files.Dispose();

   private (WorldPage page, PagePanel panel) field_tab()
   {
      WorldPage page = new() { host = host };
      page.status += said.Add;
      page.open(files.path("world.json"));
      page.view();
      page.show_panel("map_field");
      return (page, page.panel);
   }

   [Fact]
   public void names_go_from_the_world_to_its_maps()
   {
      (WorldPage page, PagePanel panel) = field_tab();
      host.answer("dark").answer("deep");
      panel.view().press("add map_tags");
      panel.view().find<Check>("tags dark").set(true);
      panel.view().find<NumberField>("Darkness (0: lit)").commit(2);
      panel.view().find<EntryList>("map_tags").select("dark");
      panel.view().press("rename map_tags");
      JsonObject map = page.session!.world.map("field").data;
      Assert.Equal(["deep"], map.array("tags")!);
      Assert.Equal(2, map.integer("darkness", 0));
      panel.view().press("remove map_tags");
      Assert.Contains(said, text => text == "'deep' is used by field");
      page.undo();
      Assert.Equal(["dark"], page.session.world.map("field").data.array("tags")!);
   }

   [Fact]
   public void levels_rules_and_flight_points_are_edited()
   {
      (WorldPage page, PagePanel panel) = field_tab();
      JsonObject data() => page.session!.world.file.data;
      panel.view().press("Add level");
      Assert.Equal(5, MapField.darkness_levels(data()).Count);
      panel.view().find<Table>("levels").commit!(4, 1, "20");
      Assert.Equal(new DarknessLevel(20, 16), MapField.darkness_levels(data())[4]);
      host.answer("indoors").answer("home");
      panel.view().press("add map_kinds");
      panel.view().press("add rule");
      panel.view().find<Table>("rules").commit!(0, 1, "indoors");
      Assert.Equal("indoors", MapField.fade_rules(data())[0].text("to"));
      panel.view().press("add flight");
      panel.view().find<NumberField>("flight x").commit(4);
      Assert.Equal(4, MapField.flight_points(data())[0].cell.x);
      Assert.False(panel.view().shows<Label>("problem"));
   }

   [Fact]
   public void a_saved_rename_reaches_the_field_actions()
   {
      Directory.CreateDirectory(files.path("reference"));
      File.WriteAllText(files.path("reference/project.json"), """{"schema": "capsule.project/1", "battle": "battle.json"}""");
      File.WriteAllText(files.path("battle.json"), """{"schema": "capsule.battle/1", "structure": "structure.json"}""");
      File.WriteAllText(files.path("structure.json"),
                        """{"schema": "capsule.structure/1", "field_actions": [{"name": "cut", "target": {"object": "bush"}}]}""");
      World world = files.open();
      world.file.edit("add", () => MapField.add_name(world.file.data, MapField.OBJECT_KINDS, "bush"));
      world.save_all();
      Assert.Equal(["field action cut"], MapField.users(world, MapField.OBJECT_KINDS, "bush"));
      MapField.rename_name(world, MapField.OBJECT_KINDS, "bush", "shrub");
      Assert.Contains("bush", File.ReadAllText(files.path("structure.json")));
      world.save_all();
      Assert.Contains("shrub", File.ReadAllText(files.path("structure.json")));
   }

   [Fact]
   public void the_frame_is_a_tree_of_items_and_branches()
   {
      FramePage page = open_frame();
      FieldFramePanel panel = page.frame;
      JsonArray frame() => panel.document!.data.array("frame")!;
      Assert.Equal("The build accepts it.", panel.view().find<Label>("check").text);
      panel.view().find<EntryList>("frame").select("1.0");
      panel.view().find<TextField>("hook").commit("music");
      panel.view().press("Add hook");
      Assert.Equal(["transition", "hook:music"],
                   ((JsonObject)frame()[1]!).array("first")!.objects().Single().array("do")!);
      Assert.Equal("1.0.1", panel.view().find<EntryList>("frame").selected);
      panel.view().press("Up");
      Assert.Equal("1.0.0", panel.view().find<EntryList>("frame").selected);
      panel.view().find<EntryList>("frame").select("1");
      panel.view().press("Add else");
      panel.view().press("Remove");
      Assert.Equal("1", panel.view().find<EntryList>("frame").selected);
      panel.view().find<TextField>("part name").commit("tail");
      panel.view().press("New part");
      panel.view().press("Add end");
      Assert.StartsWith("The build refuses it", panel.view().find<Label>("check").text);
      page.undo();
      Assert.Empty(FieldFrame.lines(panel.document!.data, "tail"));
   }

   [Fact]
   public void fade_warp_and_steps_are_edited()
   {
      FieldFramePanel panel = open_frame().frame;
      JsonObject data() => panel.document!.data;
      panel.view().find<Tabs>("pages").select("fade");
      panel.view().find<Choice>("Style").select(2);
      panel.view().find<NumberField>("delta").commit(4);
      Assert.Equal(4, FieldProfileEdits.fade(data())!.integer("delta", 0));
      panel.view().find<Tabs>("pages").select("warp");
      panel.view().find<NumberField>("load frames").commit(3);
      panel.view().find<Table>("frame hooks").commit!(1, 1, "music");
      Assert.Equal("hook:music", FieldProfileEdits.warp(data()).child("on_load_frame")!.text("2"));
      panel.view().find<Tabs>("pages").select("steps");
      panel.view().find<Choice>("step").select(1);
      panel.view().press("Add");
      panel.view().press("Up");
      Assert.Equal(["event", "expiry", "on_frame", "trigger"],
                   FieldProfileEdits.step_order(data()).Select(s => s.item));
      panel.view().find<TextField>("As a script releases the field (hook)").commit("close_box");
      panel.view().find<TextField>("A script's metatile (hook)").commit("tile_of");
      panel.view().find<TextField>("A script's movement type (hook)").commit("walk_of");
      Assert.Equal("hook:close_box", data().child("scripts")!.text("release"));
      Assert.Equal("hook_metatile:tile_of", data().child("field_cells")!.text("metatile"));
      Assert.Equal("hook_movement:walk_of", data().child("field_cells")!.text("movement"));
      Assert.Equal("The build accepts it.", panel.view().find<Label>("check").text);
      panel.view().find<TextField>("A script's metatile (hook)").commit("");
      panel.view().find<TextField>("A script's movement type (hook)").commit("");
      Assert.False(data().ContainsKey("field_cells"));
   }

   private FramePage open_frame()
   {
      Directory.CreateDirectory(files.path("reference"));
      File.WriteAllText(files.path("reference/field.json"), PROFILE);
      File.WriteAllText(files.path("reference/project.json"),
                        """{"schema": "capsule.project/1", "field": "reference/field.json"}""");
      FramePage page = new() { host = host };
      page.open(files.path("reference/project.json"));
      page.view();
      return page;
   }

   /// <summary>A page with the Field frame tab alone.</summary>
   private sealed class FramePage : TabbedPage
   {
      private Document? project;

      public FramePage()
      {
         frame = new FieldFramePanel(this, () => project);
         panels = [frame];
      }

      public FieldFramePanel frame { get; }

      public override string id => "project";

      public override string title => "Project";

      public override string file_key => ProjectManifest.ITSELF;

      public override IReadOnlyList<PagePanel> panels { get; }

      public override IReadOnlyList<Document> documents => project is null ? [] : [project];

      protected override void open_file(string path) => project = ProjectManifest.open(path, workspace, this);

      protected override void close_file() => project = null;
   }
}
