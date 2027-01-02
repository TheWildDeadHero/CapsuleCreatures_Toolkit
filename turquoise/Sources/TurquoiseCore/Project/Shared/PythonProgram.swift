import Foundation

/// The Python that runs the toolkit's own Python code: plugins and the engine's upgrade steps.
enum PythonProgram
{
   /// Names the Python to use before all others.
   private static let VARIABLE = "CAPSULE_PYTHON"

   /// The versions the toolkit runs on; it looks for the newest first, as its own launchers do.
   private static let VERSIONS = 10...15
   private static let NAMES = VERSIONS.reversed().map { "python3.\($0)" } + ["python3", "python"]
   private static let CHECK = "import sys; sys.exit(sys.version_info < (3, \(VERSIONS.lowerBound)))"
   private static let CHECK_SECONDS = 10.0

   /// The Python that comes with the application, in its resources (packaging/complete_editor.py puts it there).
   private static let SHIPPED = "python/bin/python3"

   static let MISSING = "Python was not found. Install Python 3.\(VERSIONS.lowerBound) or later (python.org), or " +
                        "name its program in \(VARIABLE)."

   /// The path found before: looking for it starts programs.
   private static let cache = Cache()

   private final class Cache: @unchecked Sendable
   {
      private let lock = NSLock()
      private var path: String?

      func get(_ find: () -> String?) -> String?
      {
         lock.lock()
         defer { lock.unlock() }
         path = path ?? find()
         return path
      }
   }

   private static func is_new_enough(_ path: String) -> Bool
   {
      return (try? Programs.run(path, ["-c", CHECK], seconds: CHECK_SECONDS))?.status == 0
   }

   /// The application's own Python, or nil in a build without one.
   static let shipped = Bundle.main.resourceURL.flatMap { shipped(in: $0.path) }

   static func shipped(in resources: String) -> String?
   {
      let program = Files.join(resources, SHIPPED)
      return Programs.is_program(program) ? program : nil
   }

   /// The program's path: the application's own, else the newest one installed, or nil when that is too old.
   static var found: String?
   {
      if let given = ProcessInfo.processInfo.environment[VARIABLE], !given.isEmpty
      {
         return Programs.find(given)
      }

      return shipped ?? cache.get { NAMES.lazy.compactMap(Programs.find).first(where: is_new_enough) }
   }

   static func path() throws -> String
   {
      guard let found else
      {
         throw DocumentError(MISSING)
      }

      return found
   }

   /// The environment for the toolkit's Python code. No compiled files are left beside it: it may be inside the
   /// application, which must stay as it was signed.
   /// - Parameter toolkit: the folder with the toolkit's Python package.
   static func environment(toolkit: String, engine: String?) -> [String: String]
   {
      var changes = ["PYTHONPATH": toolkit, "PYTHONDONTWRITEBYTECODE": "1", "PYTHONUTF8": "1", "PYTHONUNBUFFERED": "1"]
      changes["CAPSULE_ENGINE"] = engine
      return Programs.environment(changes)
   }
}
