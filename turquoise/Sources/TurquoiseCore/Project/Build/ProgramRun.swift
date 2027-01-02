import Foundation

/// A program that runs beside the editor and tells its output line by line.
final class ProgramRun: @unchecked Sendable
{
   /// How a program ended.
   enum End: Equatable
   {
      case exit(Int32)

      /// A signal ended it.
      case crash
   }

   /// Runs work on the thread the editor runs on.
   typealias Deliver = (@escaping @Sendable () -> Void) -> Void

   private static let NEW_LINE = UInt8(ascii: "\n")

   /// Seconds a stopped program gets to end by itself.
   private static let PATIENCE = 3.0

   /// Seconds an ended program's output is still waited for: a program it left behind may keep it open.
   private static let LAST_OUTPUT = 2.0

   private let process = Process()
   private let on_lines: ([String]) -> Void
   private let on_end: (End) -> Void
   private let deliver: Deliver

   /// Set on the editor's thread: a stopped program tells nothing more.
   private var is_stopped = false

   /// Set on the editor's thread: the end is told once.
   private var has_ended = false

   /// Starts a program.
   /// - Parameter on_lines: gets the lines of its output and its errors as they come.
   init(_ step: BuildPlan.Step, host: BuildHost, deliver: @escaping Deliver, on_lines: @escaping ([String]) -> Void,
        on_end: @escaping (End) -> Void) throws
   {
      self.deliver = deliver
      self.on_lines = on_lines
      self.on_end = on_end

      guard let name = step.command.first, let program = host.find(name) else
      {
         throw DocumentError("cannot start \(step.command.first ?? "")")
      }

      let pipe = Pipe()
      process.executableURL = URL(fileURLWithPath: program)
      process.arguments = Array(step.command.dropFirst())
      process.currentDirectoryURL = URL(fileURLWithPath: step.folder)
      process.environment = host.environment.merging(step.environment) { $1 }
      process.standardInput = FileHandle.nullDevice
      process.standardOutput = pipe
      process.standardError = pipe

      process.terminationHandler = { [weak self] _ in
         guard let self else
         {
            return
         }

         DispatchQueue.global().asyncAfter(deadline: .now() + ProgramRun.LAST_OUTPUT) { self.tell_end() }
      }

      do
      {
         try process.run()
      }
      catch
      {
         throw DocumentError("cannot start \(name)")
      }

      Thread.detachNewThread { [self] in read(pipe.fileHandleForReading) }
   }

   /// Reads until the program ends; runs on a thread of its own.
   private func read(_ output: FileHandle)
   {
      var partial = Data()

      while case let data = output.availableData, !data.isEmpty
      {
         partial.append(data)
         var lines: [String] = []

         while let end = partial.firstIndex(of: ProgramRun.NEW_LINE)
         {
            lines.append(ProgramRun.line(partial[..<end]))
            partial = partial[partial.index(after: end)...]
         }

         partial = Data(partial)
         tell(lines)
      }

      process.waitUntilExit()

      if !partial.isEmpty
      {
         tell([ProgramRun.line(partial[...])])
      }

      tell_end()
   }

   private func tell_end()
   {
      let end = process.terminationReason == .exit ? End.exit(process.terminationStatus) : .crash
      deliver { [self] in
         if !is_stopped, !has_ended
         {
            has_ended = true
            on_end(end)
         }
      }
   }

   private static func line(_ bytes: Data) -> String
   {
      let text = String(decoding: bytes, as: UTF8.self)
      return text.hasSuffix("\r") ? String(text.dropLast()) : text
   }

   private func tell(_ lines: [String])
   {
      if !lines.isEmpty
      {
         deliver { [self] in
            if !is_stopped
            {
               on_lines(lines)
            }
         }
      }
   }

   /// Stops the program and the programs it started. Nothing more is told of it.
   func stop()
   {
      is_stopped = true
      let id = process.processIdentifier

      guard process.isRunning, id > 0 else
      {
         return
      }

      // A build's compilers are in the group of the program that started them.
      let target = getpgid(id) == id ? -id : id
      kill(target, SIGTERM)
      DispatchQueue.global().asyncAfter(deadline: .now() + ProgramRun.PATIENCE)
      { [process] in
         if process.isRunning
         {
            kill(target, SIGKILL)
         }
      }
   }
}
