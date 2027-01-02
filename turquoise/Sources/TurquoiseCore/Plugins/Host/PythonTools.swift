import Foundation

/// The toolkit's own Python programs: its command line, and the windows of the Python editor that plugins draw in.
struct PythonTools
{
   /// A window of the Python editor.
   enum Window: String
   {
      case plugin_panel = "plugin-panel"
      case map_editor = "map-editor"

      fileprivate var module: String
      {
         return self == .plugin_panel ? "capsule_studio.ui.panel_app" : "capsule_studio.ui.world_app"
      }
   }

   private static let COMMAND_LINE = "capsule_studio.cli"

   /// The toolkit's program that makes the environment its windows run in, and installs what they need.
   private static let ENVIRONMENT = "toolkit/env.py"
   private static let FIND_LIBRARY = "import PySide6"
   private static let CHECK_SECONDS = 60.0

   /// Names the folder of that environment, and the one used for a toolkit inside the application: that must stay as it
   /// was signed.
   private static let PLACE = "CAPSULE_STUDIO_VENV"
   private static let SHIPPED_PLACE = "CapsuleCreatures Studio/python"

   /// The folder with the toolkit's Python package.
   let toolkit: String
   let engine: String?

   /// Whether the toolkit is the one inside the application.
   let is_shipped: Bool

   private var root: String { Files.folder(of: toolkit) }

   private var environment: [String: String]
   {
      var found = PythonProgram.environment(toolkit: toolkit, engine: engine)

      if is_shipped, found[PythonTools.PLACE] == nil,
         let folder = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
      {
         found[PythonTools.PLACE] = Files.join(folder.path, PythonTools.SHIPPED_PLACE)
      }

      return found
   }

   private func step(_ title: String, _ words: [String]) throws -> BuildPlan.Step
   {
      return BuildPlan.Step(title: title, command: [try PythonProgram.path()] + words, folder: root,
                            environment: environment)
   }

   /// A command of the toolkit's command line.
   func command(_ title: String, _ words: [String]) throws -> BuildPlan.Step
   {
      return try step(title, ["-m", PythonTools.COMMAND_LINE] + words)
   }

   /// How a window can be opened.
   enum Way
   {
      /// All it needs is installed.
      case ready(BuildPlan.Step)

      /// The toolkit downloads the library the window is drawn with first.
      case download(BuildPlan.Step)
   }

   func window(_ window: Window, _ title: String, _ words: [String]) throws -> Way
   {
      let python = try PythonProgram.path()
      let program = Files.join(root, PythonTools.ENVIRONMENT)
      let has_program = Files.is_file(program)
      let run = try step(title, [program, "run", window.rawValue] + words)

      if has_program, succeeds(python, [program, "status", "--check"])
      {
         return .ready(run)
      }

      if succeeds(python, ["-c", PythonTools.FIND_LIBRARY])
      {
         return .ready(try step(title, ["-m", window.module] + words))
      }

      guard has_program else
      {
         throw DocumentError("This window is drawn with PySide6, which is not installed for \(python). Install it " +
                             "with: \(python) -m pip install PySide6")
      }

      return .download(run)
   }

   private func succeeds(_ program: String, _ words: [String]) -> Bool
   {
      let environment = environment
      return (try? Programs.run(program, words, environment: environment,
                                seconds: PythonTools.CHECK_SECONDS))?.status == 0
   }
}
