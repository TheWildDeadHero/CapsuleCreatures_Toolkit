import Foundation

/// The Python program the open game's plugins run in: it is asked one question at a time, a line of JSON each way
/// (python/plugin_host.py).
///
/// A plugin is somebody else's code. It may crash or never answer; neither stops the editor.
final class PluginProcess: @unchecked Sendable
{
   /// The program, from the folder the toolkit is in.
   static let SCRIPT = "turquoise/python/plugin_host.py"

   /// Seconds an answer may take; the first one waits for the plugins to load.
   private static let SECONDS = 60.0

   private static let NEW_LINE = UInt8(ascii: "\n")

   /// Lines kept of what the plugins print.
   private static let PRINTED_LINES = 200

   private let process = Process()
   private let questions = Pipe()

   /// One question at a time.
   private let turn = NSLock()

   /// Guards what the reading threads write.
   private let guarded = NSLock()
   private let answered = DispatchSemaphore(value: 0)
   private var answers: [Data] = []
   private var printed: [String] = []
   private var has_ended = false

   /// Starts the plugins of a game.
   /// - Parameter folders: the plugins' folders, in the order they load in.
   /// - Parameter toolkit: the folder with the toolkit's Python package.
   init(_ manifest: String, _ folders: [String], toolkit: String, engine: String?) throws
   {
      let script = Files.join(Files.folder(of: toolkit), PluginProcess.SCRIPT)

      guard Files.is_file(script) else
      {
         throw DocumentError("The program that runs plugins is missing: \(script)")
      }

      // A program that ended would otherwise end the editor with it, when the editor writes to it.
      signal(SIGPIPE, SIG_IGN)

      let (output, errors) = (Pipe(), Pipe())
      process.executableURL = URL(fileURLWithPath: try PythonProgram.path())
      process.arguments = [script, manifest] + folders
      process.environment = PythonProgram.environment(toolkit: toolkit, engine: engine)
      process.standardInput = questions
      process.standardOutput = output
      process.standardError = errors

      do
      {
         try process.run()
      }
      catch
      {
         throw DocumentError("Python did not start: \(error.localizedDescription)")
      }

      Thread.detachNewThread { [weak self] in
         PluginProcess.read(output.fileHandleForReading) { self?.take_answer($0) }
         self?.end()
      }
      Thread.detachNewThread { [weak self] in
         PluginProcess.read(errors.fileHandleForReading) { self?.take_printed(String(decoding: $0, as: UTF8.self)) }
      }
   }

   deinit { stop() }

   /// Ends the program.
   func stop()
   {
      try? questions.fileHandleForWriting.close()

      if process.isRunning
      {
         process.terminate()
      }
   }

   /// Whether it can still be asked.
   var is_running: Bool { guarded.withLock { !has_ended } }

   /// What the plugins printed lately.
   var output: [String] { guarded.withLock { printed } }

   // -- the reading threads ------------------------------------------------------------------------------------------

   private static func read(_ file: FileHandle, _ take: (Data) -> Void)
   {
      var partial = Data()

      while case let data = file.availableData, !data.isEmpty
      {
         partial.append(data)

         while let end = partial.firstIndex(of: NEW_LINE)
         {
            take(partial[..<end])
            partial = Data(partial[partial.index(after: end)...])
         }
      }

      if !partial.isEmpty
      {
         take(partial)
      }
   }

   private func take_answer(_ line: Data)
   {
      guarded.withLock { answers.append(Data(line)) }
      answered.signal()
   }

   private func take_printed(_ line: String)
   {
      guarded.withLock
      {
         printed.append(line)
         printed = printed.suffix(PluginProcess.PRINTED_LINES)
      }
   }

   private func end()
   {
      guarded.withLock { has_ended = true }
      answered.signal()
   }

   // -- questions ----------------------------------------------------------------------------------------------------

   /// Asks a question and waits for its answer. May be called from any thread.
   func ask(_ question: JsonObject) throws -> Json
   {
      turn.lock()
      defer { turn.unlock() }

      guard is_running else
      {
         throw stopped
      }

      do
      {
         try questions.fileHandleForWriting.write(contentsOf: Data((JsonText.format_flat(.object(question))
                                                                    + "\n").utf8))
      }
      catch
      {
         throw stopped
      }

      guard answered.wait(timeout: .now() + PluginProcess.SECONDS) == .success else
      {
         // A late answer would be taken for the next question's.
         stop()
         throw DocumentError("The game's plugins did not answer within \(Int(PluginProcess.SECONDS)) seconds. Load " +
                             "them again on the Plugins page.")
      }

      let line = guarded.withLock { answers.isEmpty ? nil : answers.removeFirst() }

      guard let line, let answer = try JsonText.parse(String(decoding: line, as: UTF8.self)).object else
      {
         throw stopped
      }

      if let refusal = answer.text("error")
      {
         throw DocumentError(refusal)
      }

      return answer["ok"]
   }

   private var stopped: DocumentError
   {
      let last = output.last { !$0.trimmed.isEmpty }.map { " (\($0.trimmed))" } ?? ""
      return DocumentError("The program the plugins run in has stopped\(last). Load them again on the Plugins page.")
   }
}
