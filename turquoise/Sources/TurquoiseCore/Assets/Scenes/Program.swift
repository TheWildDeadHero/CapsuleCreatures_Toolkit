import Foundation

/// Runs a program and waits for it.
struct Program
{
   private static let FOLDER = "turquoise-"

   let path: String

   var name: String { Files.name(of: path) }

   /// Whether there is a file at a path.
   static func is_file(_ path: String) -> Bool
   {
      var is_folder: ObjCBool = false
      return FileManager.default.fileExists(atPath: path, isDirectory: &is_folder) && !is_folder.boolValue
   }

   /// Whether the file is there and may be run.
   static func can_run(_ path: String) -> Bool { is_file(path) && FileManager.default.isExecutableFile(atPath: path) }

   /// Runs the program in a folder of its own, which is gone afterwards.
   /// - Parameters:
   ///   - arguments: gives its arguments for the folder.
   ///   - seconds: after how long it is stopped.
   ///   - read: takes what is wanted out of the folder.
   /// - Returns: its exit status, what it printed and what `read` took.
   func run<Found>(within seconds: Double, _ arguments: (_ folder: String) -> [String],
                   read: (_ folder: String) -> Found) throws -> (status: Int, output: String, found: Found)
   {
      let folder = NSTemporaryDirectory() + Program.FOLDER + UUID().uuidString
      let log = Files.join(folder, "output.txt")
      try Files.write(log, [])
      defer { try? FileManager.default.removeItem(atPath: folder) }

      // Printed into a file: a pipe that fills up would stop the program.
      let output = try FileHandle(forWritingTo: URL(fileURLWithPath: log))
      defer { try? output.close() }

      let process = Process()
      let ended = DispatchSemaphore(value: 0)
      process.executableURL = URL(fileURLWithPath: path)
      process.arguments = arguments(folder)
      process.standardOutput = output
      process.standardError = output
      process.terminationHandler = { _ in ended.signal() }

      do
      {
         try process.run()
      }
      catch
      {
         throw DocumentError("\(name): \(error.localizedDescription)")
      }

      guard ended.wait(timeout: .now() + seconds) == .success else
      {
         process.terminate()
         throw DocumentError("\(name): it did not end within \(Int(seconds)) seconds")
      }

      let text = String(decoding: try Files.read(log), as: UTF8.self)
      return (Int(process.terminationStatus), text.trimmed, read(folder))
   }
}
