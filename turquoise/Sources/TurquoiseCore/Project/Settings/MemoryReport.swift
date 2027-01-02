import Foundation

/// How much of the GBA's memory a linked program takes.
struct MemoryReport: Equatable
{
   let name: String
   let ewram_used: Int
   let ewram_bytes: Int
   let iwram_used: Int
   let iwram_bytes: Int

   /// Bytes left for the stack, and those that must be left.
   let stack: Int
   let reserve: Int

   private static let PERCENT = 100

   var ewram_free: Int { ewram_bytes - ewram_used }

   /// Whether the link with its checks on would pass.
   var fits: Bool { ewram_free >= 0 && stack >= reserve }

   /// What does not fit, with what helps.
   var problems: [String]
   {
      var found: [String] = []

      if ewram_free < 0
      {
         found.append("EWRAM is \(-ewram_free) B over its \(ewram_bytes) B: move screen state into the screen arena " +
                      "(capsule/screen/arena.h)")
      }

      if stack < reserve
      {
         found.append("IWRAM leaves \(stack) B of stack, less than the \(reserve) B reserve: move statics to " +
                      "CAPSULE_EWRAM_BSS")
      }

      return found
   }

   /// The report as the engine prints it.
   var line: String
   {
      return "GBA memory (\(name)): EWRAM \(ewram_used) of \(ewram_bytes) B (\(ewram_free) B free); IWRAM code + " +
             "data \(iwram_used) of \(iwram_bytes) B, stack \(stack) B (reserve \(reserve) B)" +
             (fits ? "" : " - DOES NOT FIT")
   }

   /// How much of the used EWRAM is the screen arena.
   func arena_share(_ arena: Int) -> String
   {
      if arena > ewram_used
      {
         return "the screen arena (\(arena) B) is more than the \(ewram_used) B of EWRAM it uses: this program links " +
                "no arena (it opens no screens) or a smaller one"
      }

      let share = ewram_used == 0 ? 0 : arena * MemoryReport.PERCENT / ewram_used
      return "the screen arena (\(arena) B) is \(share)% of the \(ewram_used) B of EWRAM it uses"
   }
}

/// Reads memory reports: from a build's output and from linked programs.
enum MemoryReports
{
   private static let REPORT = Pattern(#"GBA memory \(([^)]*)\): EWRAM (-?\d+) of (\d+) B \((-?\d+) B free\); "# +
                                       #"IWRAM code \+ data (-?\d+) of (\d+) B, stack (-?\d+) B "# +
                                       #"\(reserve (\d+) B\)(.*)$"#)
   private static let FAILURE = Pattern(#"GBA memory: (?:EWRAM|IWRAM) [^"\n]*"#)
   private static let SYMBOL = Pattern(#"^([0-9a-fA-F]+) [A-Za-z] (\S+)$"#)
   private static let REGION = Pattern(#"set\((\w+)\s+(0x[0-9a-fA-F]+|\d+)\)"#)

   /// Where a program's data ends, where its heap starts and where its stack does.
   private static let DATA_END = "__sbss_end__"
   private static let HEAP_START = "__iheap_start"
   private static let STACK_START = "__sp_usr"

   private static let SCRIPT = "cmake/gba_memory_report.cmake"
   private static let REGIONS = ["ewram_start": 0x02000000, "ewram_bytes": 262144, "iwram_start": 0x03000000,
                                 "iwram_bytes": 32768]

   private static let HEX = 16

   /// The start of a program file, and where it names its processor.
   private static let MAGIC: [UInt8] = [0x7F, 0x45, 0x4C, 0x46]
   private static let MACHINE = 18
   private static let ARM: [UInt8] = [40, 0]

   /// Folders searched for programs below the build folder.
   private static let DEPTH = 3
   private static let LISTER_SECONDS = 30.0

   /// The reports and the failed checks in a build's output.
   static func parse(_ log: String) -> (reports: [MemoryReport], failures: [String])
   {
      var reports: [MemoryReport] = []
      var failures: [String] = []

      for line in log.python_lines
      {
         if let match = REPORT.first(in: line)
         {
            let number = { Int(match.text($0)) ?? 0 }
            reports.append(MemoryReport(name: match.text(1), ewram_used: number(2), ewram_bytes: number(3),
                                        iwram_used: number(5), iwram_bytes: number(6), stack: number(7),
                                        reserve: number(8)))
         }
         else if let failure = FAILURE.first(in: line)?.text(0), !failures.contains(failure)
         {
            failures.append(failure.trimmed_end(of: ".; "))
         }
      }

      return (reports, failures)
   }

   private static func regions(_ engine: String?) -> [String: Int]
   {
      var found = REGIONS

      guard let engine, let text = try? Files.text(Files.join(engine, SCRIPT)) else
      {
         return found
      }

      for match in REGION.all(in: text) where found[match.text(1)] != nil
      {
         found[match.text(1)] = PythonNumber.parse(match.text(2))
      }

      return found
   }

   /// A report from the symbols of a linked program.
   static func report(symbols: String, _ name: String, reserve: Int, engine: String?) throws -> MemoryReport
   {
      var found: [String: Int] = [:]

      for line in symbols.python_lines
      {
         if let match = SYMBOL.start(of: line.trimmed)
         {
            found[match.text(2)] = Int(match.text(1), radix: HEX)
         }
      }

      guard let end = found[DATA_END], let heap = found[HEAP_START], let stack = found[STACK_START] else
      {
         let missing = [DATA_END, HEAP_START, STACK_START].filter { found[$0] == nil }.joined(separator: ", ")
         throw DocumentError("\(name) has no \(missing) (not a GBA program linked by the engine)")
      }

      let regions = regions(engine)
      return MemoryReport(name: name, ewram_used: end - regions["ewram_start"]!, ewram_bytes: regions["ewram_bytes"]!,
                          iwram_used: heap - regions["iwram_start"]!, iwram_bytes: regions["iwram_bytes"]!,
                          stack: stack - heap, reserve: reserve)
   }

   private static func is_program(_ path: String) -> Bool
   {
      guard path.hasSuffix(".elf"), Files.is_file(path), let file = FileHandle(forReadingAtPath: path) else
      {
         return false
      }

      defer { try? file.close() }
      let start = [UInt8]((try? file.read(upToCount: MACHINE + ARM.count)) ?? Data())
      return start.starts(with: MAGIC) && Array(start.dropFirst(MACHINE)) == ARM
   }

   /// The linked GBA programs of a build folder, newest first.
   static func programs(_ folder: String) -> [String]
   {
      var folders = [folder]
      var found: [String] = []

      for _ in 0...DEPTH
      {
         let entries = folders.flatMap(Files.entries)
         found += entries.filter(is_program)
         folders = entries.filter(Files.is_folder)
      }

      let times = Dictionary(uniqueKeysWithValues: found.map { ($0, Files.changed($0) ?? .distantPast) })
      return found.sorted { times[$0]! > times[$1]! }
   }

   /// The memory use of each GBA program of a build folder, and why some could not be read.
   static func read(_ folder: BuildFolder) throws -> (reports: [MemoryReport], errors: [String])
   {
      let reserve = try folder.settings().reserve
      let lister = folder.symbol_lister()
      var reports: [MemoryReport] = []
      var errors: [String] = []

      for program in programs(folder.path)
      {
         do
         {
            guard let lister else
            {
               throw DocumentError("no nm found (install devkitARM or binutils, or configure a GBA build folder)")
            }

            let outcome = try Programs.run(lister, [program], seconds: LISTER_SECONDS)
            let file = Files.name(of: program)

            guard outcome.status == 0 else
            {
               let reason = outcome.errors.trimmed
               throw DocumentError("\(lister) \(file): \(reason.isEmpty ? "failed" : reason)")
            }

            reports.append(try report(symbols: outcome.output, String(file.dropLast(".elf".count)), reserve: reserve,
                                      engine: folder.engine))
         }
         catch
         {
            errors.append(words(for: error))
         }
      }

      return (reports, errors)
   }
}
