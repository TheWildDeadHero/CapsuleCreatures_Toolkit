import XCTest
@testable import TurquoiseCore

/// The Plugins page: turning plugins on, their data, commands and checks. The plugins run in Python, as they do in the
/// program.
final class PluginsPageTests: XCTestCase
{
   private static let SECONDS = 60.0

   /// Names a real engine: connectors are declared with its tools. Not the name the program looks for, which would give
   /// every test that engine.
   private static let ENGINE = "TURQUOISE_TEST_ENGINE"
   private static let SAMPLE = "samples/plugins/party_moods"

   private static let MANIFEST = """
      {"schema": "capsule.plugin/1", "id": "acme.NAME", "title": "TITLE", "version": "2026.10.17.0690", "api": 4,
       "requires": {"plugins": [NEEDS]}, "extension": {"module": "part.extension"}, "editor": {"notes": "About TITLE."}}
      """

   /// A plugin with a command that renames the game, a check, a window and a map tool.
   private static let CODE = """
      import json
      from capsule_studio.plugins.native import NativePanel, heading
      from capsule_studio.plugins.registry import Diagnostic, MapTool

      class Stamp(MapTool):
         id = "stamp"

      class Notes(NativePanel):
         def form(self):
            return heading("title", "Notes")

      def arguments(parser):
         parser.add_argument("name", help="The new name")
         parser.add_argument("--loud", action="store_true")
         parser.add_argument("--how", choices=["fast", "slow"])

      def rename(args):
         text = open(args.project).read()
         name = args.name.upper() if args.loud else args.name
         open(args.project, "w").write(text.replace("Test Game", name))
         print("renamed to", name, args.how)

      def check(project, map_name):
         return [Diagnostic("warning", "too quiet", map=project.world.data["id"])]

      def register(ctx):
         ctx.add_command("rename", "Renames the game", arguments, rename)
         ctx.add_native_panel("notes", "Notes", Notes, needs="game")
         ctx.add_validator(check)
         ctx.add_map_tool(Stamp())
      """

   private var game: TestGame!
   private var studio: Studio!
   private var host: SilentHost!
   private var status = ""

   override func setUpWithError() throws
   {
      try XCTSkipIf(PythonProgram.found == nil, PythonProgram.MISSING)
      game = try TestGame()
      try add_plugin("game/plugins/notes", "notes", "Notes")
      host = SilentHost()
   }

   private func add_plugin(_ folder: String, _ name: String, _ title: String, needs: String = "") throws
   {
      let manifest = PluginsPageTests.MANIFEST.replacingOccurrences(of: "NAME", with: name)
         .replacingOccurrences(of: "TITLE", with: title).replacingOccurrences(of: "NEEDS", with: needs)
      try game.write("\(folder)/plugin.json", manifest)
      try game.write("\(folder)/part/__init__.py", "")
      try game.write("\(folder)/part/extension.py",
                     name == "notes" ? PluginsPageTests.CODE : "def register(ctx):\n   pass\n")
   }

   override func tearDown() { unsetenv("CAPSULE_ENGINE") }

   /// Uses the real engine in this test: Python code needs it.
   private func use_engine() throws -> String
   {
      let engine = ProcessInfo.processInfo.environment[PluginsPageTests.ENGINE] ?? ""
      try XCTSkipIf(!Files.is_folder(engine), "\(PluginsPageTests.ENGINE) names no engine")
      setenv("CAPSULE_ENGINE", engine, 1)
      return engine
   }

   private func open() throws
   {
      studio = Studio(shipped_engine: game.path("engine"))
      studio.host = host
      studio.on_status = { [unowned self] in status = $0 }
      studio.plugins.threads = .at_once
      try studio.open(game.project)
      studio.show_page("plugins")
   }

   private var page: Node { studio.plugins.view() }

   private var listed: [String] { studio.plugins.plugins?.document.data.texts("plugins") ?? [] }

   private func wait(_ text: String, until is_done: @escaping () -> Bool)
   {
      let limit = Date().addingTimeInterval(PluginsPageTests.SECONDS)

      while !is_done(), Date() < limit
      {
         RunLoop.main.run(until: Date().addingTimeInterval(0.01))
      }

      XCTAssertTrue(is_done(), text + "\n" + studio.plugins.runs.log.lines.joined(separator: "\n"))
   }

   func test_plugins_are_turned_on_and_off() throws
   {
      try open()
      XCTAssertEqual(try page.table(PluginListPanel.TABLE).rows.map { $0.map(\.text) },
                     [["no", "Notes", "off", "2026.10.17.0690", "plugins/notes"]])
      try page.table(PluginListPanel.TABLE).commit(0, 0, DataTable.TICKED)
      XCTAssertEqual(listed, ["plugins/notes"])
      XCTAssertEqual(try page.table(PluginListPanel.TABLE).rows[0][2].text, "loaded")
      let about = try page.code(PluginListPanel.DETAIL).text
      XCTAssertTrue(about.contains("Windows: Notes\nCommands: rename\nAlso adds: 1 map tool, 1 check"), about)
      XCTAssertEqual(studio.plugins.undo_label, "Turn on Notes")
      XCTAssertTrue(studio.dirty)

      // One from elsewhere is copied into the game; it needs one that is not there.
      try add_plugin("other/more", "more", "More", needs: "\"acme.gone\"")
      host.answer(.text(game.path("other/more")))
      try page.press("Add plugin...")
      XCTAssertEqual(listed, ["plugins/notes", "plugins/more"])
      XCTAssertTrue(Files.exists(game.path("game/plugins/more/part/extension.py")))
      let row = try page.table(PluginListPanel.TABLE).rows[1]
      XCTAssertEqual(row[2].text, "does not load")
      XCTAssertEqual(row[2].tip, "plugin acme.more: needs plugin(s) acme.gone (list them first)")
      host.answer(.text(game.path("other/more")))
      try page.press("Add plugin...")
      XCTAssertTrue(host.asked.last?.hasSuffix("or remove its folder first") == true)

      try page.press("Load later")
      XCTAssertEqual(listed, ["plugins/more", "plugins/notes"])
      try page.press("Load later")
      XCTAssertEqual(host.asked.last, "Notes: Notes is last already")
      try studio.save_all()
      XCTAssertEqual(try game.json("game/reference/project.json").texts("plugins"), listed)
      try page.table(PluginListPanel.TABLE).commit(0, 0, DataTable.CLEARED)
      try page.table(PluginListPanel.TABLE).commit(0, 0, DataTable.CLEARED)
      XCTAssertFalse(studio.plugins.plugins?.document.data.has("plugins") == true)
      studio.plugins.undo()
      XCTAssertEqual(listed, ["plugins/notes"])
   }

   func test_a_command_changes_the_game() throws
   {
      _ = try use_engine()
      try open()
      try page.table(PluginListPanel.TABLE).commit(0, 0, DataTable.TICKED)
      try page.show_tab(PluginsPage.Part.COMMANDS)
      try page.press("Run")
      XCTAssertEqual(host.asked.last, "Run command: acme.notes rename: name is needed")
      try page.enter("name (needed)", "New one")
      try page.tick("--loud", true)
      try page.pick("--how", "slow")
      try page.press("Run")
      wait("the command ends") { self.studio.plugins.runs.running.isEmpty }
      let lines = studio.plugins.runs.log.lines
      XCTAssertTrue(lines.contains("renamed to NEW ONE slow"), lines.joined(separator: "\n"))
      XCTAssertEqual(lines.last, "acme.notes rename: done")
      XCTAssertEqual(studio.game_name, "NEW ONE")
      XCTAssertEqual(studio.page.id, "plugins")
      XCTAssertEqual(studio.plugins.part, PluginsPage.Part.COMMANDS)
      XCTAssertTrue(status.hasPrefix("The game was read again"))
   }

   func test_a_window_is_drawn_in_python() throws
   {
      try open()
      try page.show_tab(PluginsPage.Part.WINDOWS)
      XCTAssertEqual(page.children[0].children.first?.label_text, "This game has no plugins")
      try page.show_tab(PluginsPage.Part.LIST)
      try page.table(PluginListPanel.TABLE).commit(0, 0, DataTable.TICKED)
      try page.show_tab(PluginsPage.Part.WINDOWS)
      XCTAssertEqual(try page.table(PluginWindowsPanel.WINDOWS).rows.map { $0.map(\.text) },
                     [["Notes", "Notes", "the game"]])
      try page.press("Open the map in the Python editor")
      XCTAssertEqual(host.asked.last, "Open window: This game has no world yet.")
   }

   func test_a_shipped_python_comes_before_the_computers() throws
   {
      XCTAssertNil(PythonProgram.shipped(in: game.path("resources")))
      try game.write("resources/python/bin/python3", "")
      let program = game.path("resources/python/bin/python3")
      XCTAssertNil(PythonProgram.shipped(in: game.path("resources")), "not a program yet")
      try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: program)
      XCTAssertEqual(PythonProgram.shipped(in: game.path("resources")), program)
      XCTAssertEqual(Programs.folders(python: program).first, game.path("resources/python/bin"))
      XCTAssertEqual(Array(Programs.folders(python: program).dropFirst()), Programs.folders(python: nil))
   }

   func test_without_python() throws
   {
      setenv("CAPSULE_PYTHON", "/nowhere/python", 1)
      defer { unsetenv("CAPSULE_PYTHON") }
      try open()
      try page.table(PluginListPanel.TABLE).commit(0, 0, DataTable.TICKED)
      XCTAssertEqual(listed, ["plugins/notes"])
      XCTAssertEqual(try page.table(PluginListPanel.TABLE).rows[0][2].text, "does not run")
      XCTAssertEqual(studio.plugins.plugins?.failure, PythonProgram.MISSING)
   }

   func test_data_on_records() throws
   {
      let sample = try Files.join(use_engine(), PluginsPageTests.SAMPLE)
      let world = try TestWorld()
      try FileManager.default.copyItem(atPath: Files.folder(of: world.path("world.json")),
                                       toPath: game.path("game/data/world"))
      let project = try game.json("game/reference/project.json")
      project["maps"] = .string("data/world/\(Files.name(of: world.path("world.json")))")
      project["plugins"] = ["plugins/party_moods", "plugins/notes"]
      try game.write("game/reference/project.json", JsonText.format(.object(project)))
      try FileManager.default.copyItem(atPath: sample, toPath: game.path("game/plugins/party_moods"))
      try open()

      try page.show_tab(PluginsPage.Part.DATA)
      try page.pick("Data on", "map")
      let map = try XCTUnwrap(studio.world.session?.world.map_names.first)
      XCTAssertEqual(try page.list(PluginDataPanel.RECORDS).selected, map)
      try page.press("Add data")
      try page.pick("Music mood", "cheerful")
      XCTAssertEqual(try page.code(PluginDataPanel.PREVIEW).text, "\(map) plays cheerful music.")
      XCTAssertTrue(studio.world.dirty)
      XCTAssertEqual(studio.plugins.undo_label, "Set Party moods (sample plugin) on map \(map)")
      try studio.save_all()
      let saved = try XCTUnwrap(studio.world.session?.world.map(map).path)
      XCTAssertEqual(try JsonText.load(saved).child("ext")?["sample.party_moods"], ["music_mood": "cheerful"])

      // A cell outside the map is the build's to refuse.
      try page.pick("Data on", "cell")
      try page.enter("Column", 4000)
      try page.press("Add data")
      try page.show_tab(PluginsPage.Part.CHECKS)
      let problems = try page.table(PluginChecksPanel.PROBLEMS)
      XCTAssertTrue(problems.rows[0][1].text.hasSuffix("cell 4000,0 is outside the map's chunks"),
                    problems.rows[0][1].text)
      XCTAssertEqual(problems.rows.last?.map(\.text).prefix(2), ["warning", "too quiet"])
      studio.plugins.show(PluginsPage.Part.DATA)
      try page.press("Remove data")
      XCTAssertFalse(try XCTUnwrap(studio.world.session?.world.map(map)).data.has("cell_ext"))

      try page.pick("Data on", "party")
      host.answer(.text(game.path("moods.csv")))
      try page.press("Export...")
      XCTAssertEqual(try Files.text(game.path("moods.csv")), "party,mood,bonus,rival\n")
      try game.write("moods.csv", "party,mood,bonus,rival\nnobody,calm,,\n")
      host.answer(.text(game.path("moods.csv")))
      try page.press("Import...")
      XCTAssertEqual(host.asked.last,
                     "Import: there is no party 'nobody' (a block goes on a record of the file itself)")
   }

   /// A plugin that keeps the name of a species in the world's manifest, and refuses a name.
   private static let HOOK = """
      def follow(change):
         if change.kind != "species":
            return []
         if change.new == "Bad":
            raise KeyError("bad name")
         document = change.open(change.project_path.parent.parent / "data/world/world.json", "capsule.world/1")
         if document.data.get("mascot") != change.old:
            return []
         if change.new is not None:
            with document.edit(change.label):
               document.data["mascot"] = change.new
         return ["the mascot"]

      def register(ctx):
         ctx.add_rename_hook(follow)
      """

   func test_renames_in_the_battle_data_follow_into_plugins() throws
   {
      let sample = try Files.join(use_engine(), PluginsPageTests.SAMPLE)
      let world = try TestWorld()
      try FileManager.default.copyItem(atPath: Files.folder(of: world.path("world.json")),
                                       toPath: game.path("game/data/world"))
      let manifest = try game.json("game/data/world/world.json")
      manifest["mascot"] = "Wisp"
      try game.write("game/data/world/world.json", JsonText.format(.object(manifest)))
      try FileManager.default.copyItem(atPath: sample, toPath: game.path("game/plugins/party_moods"))
      try add_plugin("game/plugins/mascot", "mascot", "Mascot")
      try game.write("game/plugins/mascot/part/extension.py", PluginsPageTests.HOOK)

      let project = try game.json("game/reference/project.json")
      project["maps"] = "data/world/world.json"
      project["battle"] = "data/battle/battle.json"
      project["plugins"] = ["plugins/party_moods", "plugins/mascot"]
      try game.write("game/reference/project.json", JsonText.format(.object(project)))
      try FileManager.default.createDirectory(atPath: game.path("game/data/battle"), withIntermediateDirectories: true)
      let made = try BattleProject.create(game.path("game/data/battle/battle.json"))
      try made.edit("Fill")
      {
         _ = try BattleEntries.add(made, "species", "Wisp")
         _ = try BattleEntries.add(made, "parties", "Ann")
         _ = try BattleEntries.add(made, "parties", "Bob")
         try BattleEntries.entry(made, "parties", "Ann")["ext"] = ["sample.party_moods": ["rival": "Bob"]]
      }
      try made.save_all()

      // The plugins load with the first rename; their page was not shown yet.
      studio = Studio(shipped_engine: game.path("engine"))
      studio.host = host
      studio.plugins.threads = .at_once
      XCTAssertEqual(try studio.open(game.project), [])
      let battle = try XCTUnwrap(studio.battle.project)
      try battle.edit("Rename") { _ = try BattleEntries.rename(battle, "parties", "Bob", to: "Rob") }
      let rival = {
         try BattleEntries.entry(battle, "parties", "Ann").child("ext")?.child("sample.party_moods")?["rival"] }
      XCTAssertEqual(try rival(), "Rob", studio.plugins.plugins?.failure ?? "")
      battle.battle.undo()
      XCTAssertEqual(try rival(), "Bob")

      // The plugin's own step changes the world's open document.
      XCTAssertEqual(try BattleReferences.users(battle, "species", "Wisp"), ["acme.mascot: the mascot"])
      XCTAssertThrowsError(try battle.edit("Delete") { try BattleEntries.remove(battle, "species", "Wisp") })
      try battle.edit("Rename") { _ = try BattleEntries.rename(battle, "species", "Wisp", to: "Glow") }
      let open_world = try XCTUnwrap(studio.world.session?.world.file)
      XCTAssertEqual(open_world.data.text("mascot"), "Glow")
      XCTAssertTrue(studio.world.dirty)
      battle.battle.undo()
      XCTAssertEqual(open_world.data.text("mascot"), "Wisp")
      XCTAssertThrowsError(try battle.edit("Rename")
      {
         _ = try BattleEntries.rename(battle, "species", "Wisp", to: "Bad")
      }) { XCTAssertTrue(words(for: $0).hasPrefix("plugin acme.mascot: its rename hook failed"), words(for: $0)) }
      XCTAssertEqual(battle.names_of("species"), ["Wisp"])

      // Battle data opened alone finds the plugins of the game it belongs to.
      try studio.save_all()
      XCTAssertEqual(try studio.open(game.path("game/data/battle/battle.json")), [])
      let lone = try XCTUnwrap(studio.battle.project)
      try lone.edit("Rename") { _ = try BattleEntries.rename(lone, "species", "Wisp", to: "Glow") }
      try studio.save_all()
      XCTAssertEqual(try game.json("game/data/world/world.json").text("mascot"), "Glow")
   }
}

private extension Node
{
   var label_text: String?
   {
      if case .label(let text, _) = kind { return text }
      return nil
   }
}
