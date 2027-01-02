import Foundation

/// The programs the bench is built with: CMake and a C++ compiler.
public enum BenchToolchain
{
   private static let CMAKE_MIN = (major: 3, minor: 24)
   private static let COMPILERS = ["c++", "g++", "clang++", "cl"]
   private static let COMPILER_VARIABLE = "CXX"
   private static let PATH_VARIABLE = "PATH"
   private static let VERSION_SECONDS = 20.0
   static let CMAKE = "cmake"

   /// Folders of programs an application started from the Finder does not have in its PATH.
   private static let MORE_FOLDERS = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"]

   /// The folders programs are looked for in.
   private static var folders: [String]
   {
      let given = (ProcessInfo.processInfo.environment[PATH_VARIABLE] ?? "").split(separator: ":").map(String.init)
      return given + MORE_FOLDERS.filter { !given.contains($0) }
   }

   /// The environment the programs run with.
   static var environment: [String: String]
   {
      return ProcessInfo.processInfo.environment.merging([PATH_VARIABLE: folders.joined(separator: ":")]) { $1 }
   }

   /// The full path of a program, or nil when it is not on this computer.
   static func find(_ name: String) -> String?
   {
      let places = name.contains("/") ? [name] : folders.map { "\($0)/\(name)" }
      return places.first(where: FileManager.default.isExecutableFile)
   }

   /// What is wrong with CMake here, or nil.
   private static func missing_cmake() -> String?
   {
      let wanted = "CMake \(CMAKE_MIN.major).\(CMAKE_MIN.minor) or newer"

      guard let cmake = find(CMAKE) else
      {
         return "\(wanted) (cmake on PATH)"
      }

      let told = try? BenchProcess().run([cmake, "--version"], seconds: VERSION_SECONDS).output

      guard let found = told?.firstMatch(of: #/(\d+)\.(\d+)/#), let major = Int(found.1), let minor = Int(found.2) else
      {
         return "\(wanted) (found unknown)"
      }

      return (major, minor) < CMAKE_MIN ? "\(wanted) (found \(found.0))" : nil
   }

   private static func missing_compiler() -> String?
   {
      let given = ProcessInfo.processInfo.environment[COMPILER_VARIABLE]?.split(separator: " ").first.map(String.init)

      guard (COMPILERS + [given].compactMap { $0 }).allSatisfy({ find($0) == nil }) else
      {
         return nil
      }

      return "a C++20 compiler (\(BattleChecks.listed(COMPILERS)) on PATH, or \(COMPILER_VARIABLE))"
   }

   /// What the bench's build needs and this computer lacks.
   public static func missing() -> [String] { [missing_cmake(), missing_compiler()].compactMap { $0 } }

   /// What to do about it, for a message.
   public static func text(_ missing: [String]) -> String
   {
      return "The bench is a compiled engine program: building it needs \(missing.joined(separator: "; ")). Install " +
             "them (the studio's installer offers them) and run again; scenarios can be edited, validated and saved " +
             "meanwhile."
   }
}
