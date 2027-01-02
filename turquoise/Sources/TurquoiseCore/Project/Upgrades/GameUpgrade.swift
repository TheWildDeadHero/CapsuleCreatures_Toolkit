import Foundation

/// The upgrade of a game made with an older release: its data files in older formats, and what changes in them.
///
/// The steps are the engine's own, in Python, so that the build and both editors agree on them. An engine without any
/// step has nothing to upgrade, and no Python is needed to tell.
struct GameUpgrade
{
   private static let STEPS = "tools/migrations/steps"
   private static let TOOL = "tools/migrate_project.py"
   private static let PYTHON_ENDING = ".py"
   private static let NO_STEP = "__init__.py"
   private static let BACKUPS = "upgrade-backups"
   private static let SKIPPED: Set = [BACKUPS, "build", ".venv", "node_modules", "__pycache__"]
   private static let DATA_ENDING = ".json"
   private static let NOTE = "note: "
   private static let ERROR = "error: "
   private static let ORIGINALS = "originals in "
   private static let SECONDS = 120.0
   private static let SHOWN_LINES = 12

   /// The tool's answer when files wait for an upgrade.
   private static let PENDING: Int32 = 3

   /// The game's folder.
   let game: String

   /// How many files change.
   let count: Int

   /// What changes, and what the user should look at afterwards.
   let lines: [String]
   let notes: [String]

   /// The files that can't be upgraded, each with the reason. Then nothing is written.
   let refused: [String]

   private let engine: String

   /// Whether the engine has steps at all.
   private static func has_steps(_ engine: String) -> Bool
   {
      return Files.entries(in: Files.join(engine, STEPS)).contains {
         $0.hasSuffix(PYTHON_ENDING) && Files.name(of: $0) != NO_STEP
      }
   }

   /// Works out what upgrading a game would change. Nothing is written.
   static func plan(_ project: String, engine: String) throws -> GameUpgrade
   {
      let game = ProjectManifest.game_folder(project)

      guard has_steps(engine) else
      {
         return GameUpgrade(game: game, count: 0, lines: [], notes: [], refused: unreadable(game), engine: engine)
      }

      let done = try run(game, ["--check"], engine)
      let lines = done.output.split(separator: "\n").map(String.init)
      let errors = done.errors.split(separator: "\n").filter { $0.hasPrefix(ERROR) }
         .map { String($0.dropFirst(ERROR.count)) }
      let summary = lines.last ?? ""

      guard done.status == 0 || done.status == PENDING || !errors.isEmpty else
      {
         throw DocumentError("the engine could not check the game's files: \(done.errors.trimmed)")
      }

      let count = done.status == PENDING ? Int(summary.dropFirst("\(game): ".count).prefix { $0.isNumber }) ?? 0 : 0
      let changes = done.status == PENDING ? lines.dropLast() : []
      return GameUpgrade(game: game, count: count, lines: changes.filter { !$0.hasPrefix(NOTE) },
                         notes: changes.filter { $0.hasPrefix(NOTE) }.map { String($0.dropFirst(NOTE.count)) },
                         refused: errors, engine: engine)
   }

   private static func run(_ game: String, _ options: [String], _ engine: String) throws -> Programs.Outcome
   {
      return try Programs.run(PythonProgram.path(), [Files.join(engine, TOOL), game] + options, seconds: SECONDS)
   }

   /// The data files that are no text: an upgrade can't read them.
   private static func unreadable(_ game: String) -> [String]
   {
      return Files.all_files(in: game).filter { $0.hasSuffix(DATA_ENDING) }.compactMap { path in
         let relative = Files.relative(path, to: game)
         let folders = relative.split(separator: "/").dropLast().map(String.init)

         guard !folders.contains(where: { SKIPPED.contains($0) || $0.hasPrefix(".") }) else
         {
            return nil
         }

         guard let bytes = try? Files.read(path) else
         {
            return "\(relative): cannot read (the file can't be opened)"
         }

         return String(bytes: bytes, encoding: .utf8) == nil ? "\(relative): cannot read (it is no text)" : nil
      }
   }

   /// Upgrades the files; the originals are copied first.
   /// - Returns: the folder with the originals, or nil when nothing had to change.
   func apply() throws -> String?
   {
      guard count > 0 else
      {
         return nil
      }

      let done = try GameUpgrade.run(game, [], engine)

      guard done.status == 0 else
      {
         let errors = done.errors.split(separator: "\n").filter { $0.hasPrefix(GameUpgrade.ERROR) }
         throw DocumentError(errors.map { String($0.dropFirst(GameUpgrade.ERROR.count)) }.joined(separator: "; "))
      }

      return done.output.trimmed.components(separatedBy: GameUpgrade.ORIGINALS).last
   }

   // -- what the user reads ------------------------------------------------------------------------------------------

   /// Lines for a question, cut when there are many.
   static func shown(_ lines: [String]) -> String
   {
      let more = lines.count - SHOWN_LINES
      return (lines.prefix(SHOWN_LINES) + (more > 0 ? ["... and \(more) more"] : [])).joined(separator: "\n")
   }

   /// The question before the upgrade.
   var question: String
   {
      return "This game was made with an older release: \(count) of its files \(count == 1 ? "is" : "are") in an " +
         "older format.\n\nUpgrade \(count == 1 ? "it" : "them") now? " +
         "The originals are copied to \(GameUpgrade.BACKUPS)/ " +
         "in the game folder first.\n\n" + GameUpgrade.shown(lines + notes.map { "note: \($0)" })
   }
}
