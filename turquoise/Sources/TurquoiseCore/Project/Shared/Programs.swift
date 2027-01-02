import Foundation

/// Finds and runs other programs.
enum Programs
{
   /// What a finished program left.
   struct Outcome
   {
      let status: Int32
      let output: String
      let errors: String
   }

   private static let PATH = "PATH"

   /// Folders programs are often in that an application started from the Finder does not have in its PATH.
   private static let MORE_FOLDERS = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"]

   /// The folders programs are looked for in. The application's own Python comes first: a game's build looks for one.
   static var folders: [String]
   {
      return folders(python: PythonProgram.shipped)
   }

   /// - Parameter python: the application's own Python, or nil when it has none.
   static func folders(python: String?) -> [String]
   {
      let given = (ProcessInfo.processInfo.environment[PATH] ?? "").split(separator: ":").map(String.init)
      return [python].compactMap { $0.map(Files.folder(of:)) } + given + MORE_FOLDERS.filter { !given.contains($0) }
   }

   /// The environment for a program, with other values in it.
   static func environment(_ changes: [String: String] = [:]) -> [String: String]
   {
      var made = ProcessInfo.processInfo.environment
      made[PATH] = folders.joined(separator: ":")
      return made.merging(changes) { $1 }
   }

   /// The full path of a program, or nil when it is not installed. A name with a "/" is a path itself.
   static func find(_ name: String) -> String?
   {
      if name.contains("/")
      {
         return is_program(name) ? name : nil
      }

      return folders.map { "\($0)/\(name)" }.first(where: is_program)
   }

   /// Whether a path is a file that can be run.
   static func is_program(_ path: String) -> Bool
   {
      return Files.is_file(path) && FileManager.default.isExecutableFile(atPath: path)
   }

   /// Runs a program to its end.
   /// - Parameter seconds: how long it may take.
   static func run(_ path: String, _ arguments: [String], input: String? = nil,
                   environment given_environment: [String: String]? = nil, seconds: Double) throws -> Outcome
   {
      let process = Process()
      process.executableURL = URL(fileURLWithPath: path)
      process.arguments = arguments
      process.environment = given_environment ?? environment()
      let (output, errors, given) = (Pipe(), Pipe(), Pipe())
      (process.standardOutput, process.standardError) = (output, errors)
      process.standardInput = input == nil ? FileHandle.nullDevice : given

      do
      {
         try process.run()
      }
      catch
      {
         throw DocumentError("\(path): \(error.localizedDescription)")
      }

      // Read beside each other: a program that fills one pipe waits until somebody reads it.
      let readers = DispatchGroup()
      let texts = [TextBox(), TextBox()]

      for (pipe, text) in zip([output, errors], texts)
      {
         DispatchQueue.global().async(group: readers)
         {
            text.set(pipe.fileHandleForReading.readDataToEndOfFile())
         }
      }

      if let input
      {
         try? given.fileHandleForWriting.write(contentsOf: Data(input.utf8))
         try? given.fileHandleForWriting.close()
      }

      guard readers.wait(timeout: .now() + seconds) == .success else
      {
         process.terminate()
         throw DocumentError("\(Files.name(of: path)) did not answer within \(Int(seconds)) seconds")
      }

      process.waitUntilExit()
      return Outcome(status: process.terminationStatus, output: texts[0].text, errors: texts[1].text)
   }
}

/// A text one thread fills and another reads afterwards.
private final class TextBox: @unchecked Sendable
{
   private let lock = NSLock()
   private var data = Data()

   func set(_ data: Data) { lock.withLock { self.data = data } }

   var text: String { lock.withLock { String(decoding: data, as: UTF8.self) } }
}
