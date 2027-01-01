import XCTest
@testable import TurquoiseCore

/// Builds a small game with programs that only pretend to build.
final class BuildPanelTests: XCTestCase
{
   /// Stands in for CMake: configuring says so, building makes a program that greets.
   private static let CMAKE = """
      #!/bin/sh
      case "$1" in
         --version) echo "cmake version 3.28.1" ;;
         --preset) echo "configured $2"; printf 'no line end' ;;
         --build)
            [ -e "$2/../../broken" ] && { echo "main.cpp:1: error" >&2; exit 3; }
            [ -e "$2/../../slow" ] && { echo started; sleep 60; }
            mkdir -p "$2/bin"
            printf '#!/bin/sh\\necho "hello from $0"\\n' > "$2/bin/capsule_Test Game"
            chmod +x "$2/bin/capsule_Test Game" ;;
      esac

      """

   private static let SECONDS = 20.0

   private var game: TestGame!
   private var studio: Studio!
   private let host = SilentHost()

   override func setUpWithError() throws
   {
      game = try TestGame()
      try program("bin/cmake", BuildPanelTests.CMAKE)
      try program("bin/c++", "#!/bin/sh\n")
      studio = Studio()
      studio.host = host
      let path = game.path("bin") + ":/usr/bin:/bin"
      let folder = game.folder
      studio.build.computer = { BuildHost(environment: ["PATH": path, "HOME": folder], cores: 2) }
      _ = try? studio.open(game.project)
      try FileManager.default.createDirectory(atPath: game.path("game/build/desktop-release"),
                                              withIntermediateDirectories: true)
   }

   private func program(_ file: String, _ text: String) throws
   {
      try game.write(file, text)
      try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: game.path(file))
   }

   private var log: [String] { (try? studio.build.view().log(BuildPanel.LOG).lines) ?? [] }

   /// Lets the programs run until something is true.
   private func wait(_ text: String, until is_done: @escaping () -> Bool)
   {
      let limit = Date().addingTimeInterval(BuildPanelTests.SECONDS)

      while !is_done(), Date() < limit
      {
         RunLoop.main.run(until: Date().addingTimeInterval(0.01))
      }

      XCTAssertTrue(is_done(), text + "\n" + log.joined(separator: "\n"))
   }

   func test_a_game_is_built() throws
   {
      XCTAssertEqual(studio.page.id, "project")
      try studio.build.bar.press("Build")
      XCTAssertTrue(studio.build.is_building)
      XCTAssertTrue(studio.build.is_log_shown)
      wait("the build ends") { !self.studio.build.is_running }
      XCTAssertEqual(studio.build.state, "Done")
      XCTAssertTrue(log.contains("configured desktop-release"))
      XCTAssertTrue(log.contains("no line end"))
      XCTAssertEqual(log.last, "==== Done")
      XCTAssertTrue(log.contains { $0.hasPrefix("built Test Game for ") && $0.hasSuffix("bin/capsule_Test Game") })
   }

   func test_the_built_game_starts() throws
   {
      try studio.build.bar.press("Build and Debug")
      wait("the game ends") { !self.studio.build.is_running }
      XCTAssertTrue(log.contains { $0.hasPrefix("hello from ") && $0.contains("desktop-debug") })
      XCTAssertTrue(log.contains("the game ended (exit status 0)"))
      XCTAssertEqual(host.asked, [])
   }

   func test_a_failed_build_says_so() throws
   {
      try game.write("game/broken", "")
      try studio.build.bar.press("Build")
      wait("the build ends") { !self.studio.build.is_running }
      XCTAssertTrue(studio.build.state.hasPrefix("Failed: This PC"))
      XCTAssertTrue(log.contains("main.cpp:1: error"))
      XCTAssertTrue(log.contains("error: building test game (desktop-release) failed (exit status 3)"))
   }

   func test_a_build_is_stopped_with_what_it_started() throws
   {
      try game.write("game/slow", "")
      try studio.build.bar.press("Build")
      wait("the build is under way") { self.log.contains("started") }
      try studio.build.bar.press("Stop")
      XCTAssertFalse(studio.build.is_running)
      XCTAssertEqual(Array(log.suffix(2).prefix(1)), ["stopped the build"])
      XCTAssertThrowsError(try studio.build.bar.press("Stop"))
   }

   func test_what_is_missing_is_told() throws
   {
      try FileManager.default.removeItem(atPath: game.path("bin/cmake"))
      let folder = game.path("bin")
      studio.build.computer = { BuildHost(environment: ["PATH": folder], cores: 2) }
      try studio.build.bar.press("Build")
      XCTAssertFalse(studio.build.is_running)
      XCTAssertTrue(host.asked.last?.contains("CMake 3.24 or newer (cmake on PATH)") == true)
   }

   func test_choices_are_remembered_for_the_game() throws
   {
      let entries = { self.studio.build.menu.entries.first { $0.label == "Build for" }?.entries ?? [] }
      entries().first { $0.label == "Game Boy Advance" }?.click?()
      entries().first { $0.label == "Debug preset" }?.click?()
      XCTAssertEqual(entries().filter(\.is_ticked).map(\.label), ["Game Boy Advance", "Debug preset"])

      host.answer(.text("Choose program..."))
      host.answer(.text("/games/emulator.EXE"))
      studio.build.menu.entries.first { $0.label == "Choose Game Boy Advance emulator..." }?.click?()
      XCTAssertEqual(studio.settings["build/emulator/gba"], "/games/emulator.EXE")
      XCTAssertEqual(Emulators.command(of: "/games/emulator.EXE"), ["wine", "/games/emulator.EXE"])
   }

   func test_the_log_keeps_the_last_lines()
   {
      let log = OutputLog()
      (0..<30).forEach { part in log.add((0..<1000).map { "\(part * 1000 + $0)" }) }
      XCTAssertEqual(log.lines.last, "29999")
      XCTAssertEqual(log.lines.first, "\(log.dropped)")
      XCTAssertLessThanOrEqual(log.lines.count, 21000)
      log.clear()
      XCTAssertEqual(log.end, 30000)
   }
}
