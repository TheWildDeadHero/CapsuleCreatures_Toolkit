import Foundation

/// Runs one program after the other, each to its end; another thread can stop it.
final class BenchProcess: @unchecked Sendable
{
   /// What a program left.
   struct Outcome
   {
      let status: Int
      let output: String
      let errors: String
   }

   private static let NEW_LINE = UInt8(ascii: "\n")

   private let lock = NSLock()
   private var process: Process?
   private var was_stopped = false

   var is_stopped: Bool { lock.withLock { was_stopped } }

   /// Lets the next program run after a stop.
   func reset() { lock.withLock { was_stopped = false } }

   /// Stops the program that runs, and those it started.
   func stop()
   {
      let running = lock.withLock {
         was_stopped = true
         return process
      }

      if let running
      {
         BenchProcess.kill(running)
      }
   }

   private static func kill(_ process: Process)
   {
      let id = process.processIdentifier

      if process.isRunning && id > 0
      {
         // A build's compilers are in the group of the program that started them.
         _ = Foundation.kill(getpgid(id) == id ? -id : id, SIGKILL)
      }
   }

   /// Reads a program's output to its end, telling each line.
   private static func read(_ file: FileHandle, _ on_line: ((String) -> Void)?) -> Data
   {
      var (all, partial) = (Data(), Data())

      while case let data = file.availableData, !data.isEmpty
      {
         all.append(data)

         guard let on_line else
         {
            continue
         }

         partial.append(data)
         var lines = partial.split(separator: NEW_LINE, omittingEmptySubsequences: false)
         partial = Data(lines.removeLast())
         lines.forEach { on_line(String(decoding: $0, as: UTF8.self)) }
      }

      if !partial.isEmpty
      {
         on_line?(String(decoding: partial, as: UTF8.self))
      }

      return all
   }

   /// Runs a program to its end.
   /// - Parameters:
   ///   - input: what it reads, or nil for nothing.
   ///   - seconds: how long it may take, or nil for as long as it needs.
   ///   - on_line: gets each line of its output and its errors as it comes; both are then the outcome's output.
   func run(_ command: [String], input: String? = nil, seconds: Double? = nil,
            on_line: ((String) -> Void)? = nil) throws -> Outcome
   {
      let name = Files.name(of: command[0])
      let program = Process()
      program.executableURL = URL(fileURLWithPath: command[0])
      program.arguments = Array(command.dropFirst())
      program.environment = BenchToolchain.environment
      let (output, errors, given) = (Pipe(), Pipe(), Pipe())
      program.standardOutput = output
      program.standardError = on_line == nil ? errors : output
      program.standardInput = input == nil ? FileHandle.nullDevice : given

      try lock.withLock
      {
         guard !was_stopped else
         {
            throw BenchCancelled()
         }

         do
         {
            try program.run()
         }
         catch
         {
            throw DocumentError("cannot start \(name): \(TurquoiseCore.words(for: error))")
         }

         process = program
      }

      defer { lock.withLock { process = nil } }

      let late = Late()
      let timer = DispatchWorkItem
      {
         late.set()
         BenchProcess.kill(program)
      }

      if let seconds
      {
         DispatchQueue.global().asyncAfter(deadline: .now() + seconds, execute: timer)
      }

      // Read beside each other: a program that fills one pipe waits until somebody reads it.
      let readers = DispatchGroup()
      let told = Told()

      if on_line == nil
      {
         DispatchQueue.global().async(group: readers) { told.set(BenchProcess.read(errors.fileHandleForReading, nil)) }
      }

      if let input
      {
         DispatchQueue.global().async(group: readers)
         {
            try? given.fileHandleForWriting.write(contentsOf: Data(input.utf8))
            try? given.fileHandleForWriting.close()
         }
      }

      let text = BenchProcess.read(output.fileHandleForReading, on_line)
      readers.wait()
      program.waitUntilExit()
      timer.cancel()

      guard !is_stopped else
      {
         throw BenchCancelled()
      }

      guard !late.is_set else
      {
         throw DocumentError("\(name) took longer than \(Int(seconds ?? 0)) s")
      }

      return Outcome(status: Int(program.terminationStatus), output: String(decoding: text, as: UTF8.self),
                     errors: String(decoding: told.data, as: UTF8.self))
   }
}

/// The work on a bench was stopped by the person.
public struct BenchCancelled: MessageError
{
   public var message: String { "cancelled" }
}

/// Whether a program ran out of time.
private final class Late: @unchecked Sendable
{
   private let lock = NSLock()
   private var is_late = false

   var is_set: Bool { lock.withLock { is_late } }
   func set() { lock.withLock { is_late = true } }
}

/// What one thread reads and another gets afterwards.
private final class Told: @unchecked Sendable
{
   private let lock = NSLock()
   private var given = Data()

   var data: Data { lock.withLock { given } }
   func set(_ data: Data) { lock.withLock { given = data } }
}
