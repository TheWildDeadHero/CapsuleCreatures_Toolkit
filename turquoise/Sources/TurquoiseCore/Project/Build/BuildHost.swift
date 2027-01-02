import Foundation

/// The computer a game is built on: its environment and the programs on it.
struct BuildHost
{
   private static let PATH = "PATH"
   private static let HOME = "HOME"
   private static let SEPARATOR: Character = ":"

   let environment: [String: String]

   /// Processor cores: the builds use them all.
   let cores: Int

   /// The computer the program runs on.
   static var current: BuildHost
   {
      return BuildHost(environment: Programs.environment(), cores: ProcessInfo.processInfo.activeProcessorCount)
   }

   /// An environment variable, or nil when it is not set or empty.
   func value(_ name: String) -> String? { environment[name].flatMap { $0.isEmpty ? nil : $0 } }

   /// The user's folder.
   var home: String { value(BuildHost.HOME) ?? NSHomeDirectory() }

   /// The full path of a program, or nil when it is not installed. A name with a "/" is a path itself.
   func find(_ name: String) -> String?
   {
      if name.contains("/")
      {
         return Programs.is_program(name) ? name : nil
      }

      let folders = (value(BuildHost.PATH) ?? "").split(separator: BuildHost.SEPARATOR)
      return folders.map { "\($0)/\(name)" }.first(where: Programs.is_program)
   }
}
