import Foundation

/// Counts the bytes each engine module takes in a linked program, from its symbol listing or its link map.
struct LinkedBytes
{
   private static let MAP_START = "Linker script and memory map"
   private static let GAME = "game"
   private static let TOOLCHAIN = "toolchain"
   private static let OTHER = "other"

   /// What a symbol listing has a line for but takes no memory of its own.
   private static let SKIPPED_KINDS = "aANnUwv-"
   private static let HEX = 16
   private static let ENGINE_LIBRARY = "libcapsule_"
   private static let SOURCES = "src"
   private static let SOURCE_ENDINGS = [".cpp", ".c", ".s"]
   private static let OBJECT_ENDINGS = [".cpp.obj", ".cpp.o", ".c.obj", ".c.o", ".s.obj", ".s.o", ".obj", ".o"]

   private static let LISTED = Pattern(#"^([0-9a-fA-F]+)\s+([0-9a-fA-F]+)\s+(\S)\s+(\S+)$"#)
   private static let SECTION = Pattern(#"^ (\.\S+)\s*$"#)
   private static let PLACED = Pattern(#"^ (\.\S+)?\s+0x([0-9a-fA-F]+)\s+0x([0-9a-fA-F]+)\s+(\S.*)$"#)
   private static let MARKED = Pattern(#"^\s{2,}0x([0-9a-fA-F]+)\s+([^\s0][^=]*)$"#)
   private static let KEPT = Pattern(#"^\.(text|rodata|data|bss|iwram|ewram|sbss|sdata)\b"#)
   private static let MEMBER = Pattern(#"\(([^()]+)\)$"#)

   private let engine_sources: String
   private let modules: Set<String>

   /// - Parameter engine: the engine's folder; its modules are the folders of src.
   init(engine: String)
   {
      engine_sources = Files.join(engine, LinkedBytes.SOURCES)
      modules = Set(Files.folders(in: engine_sources).map(Files.name))
   }

   /// The bytes of each module of a listing or map.
   func count(_ text: String) -> [String: Int]
   {
      return text.contains(LinkedBytes.MAP_START) ? count_map(text) : count_listing(text)
   }

   private func count_listing(_ text: String) -> [String: Int]
   {
      var bytes: [String: Int] = [:]

      for line in text.python_lines
      {
         guard let match = LinkedBytes.LISTED.start(of: line), !LinkedBytes.SKIPPED_KINDS.contains(match.text(3)) else
         {
            continue
         }

         let module = MangledName.module(match.text(4), modules) ?? LinkedBytes.OTHER
         bytes[module, default: 0] += Int(match.text(2), radix: LinkedBytes.HEX) ?? 0
      }

      return bytes
   }

   // -- link maps ----------------------------------------------------------------------------------------------------

   /// A piece of an object file placed in the program, with its symbols.
   private struct Piece
   {
      let section: String
      let start: Int
      let size: Int
      let file: String
      var symbols: [(start: Int, name: String)] = []
   }

   private static func number(_ text: String) -> Int { Int(text, radix: HEX) ?? 0 }

   private static func pieces(_ text: String) -> [Piece]
   {
      let lines = text.python_lines

      guard let start = lines.firstIndex(where: { $0.hasPrefix(MAP_START) }) else
      {
         return []
      }

      var pieces: [Piece] = []
      var waiting = ""
      var is_open = false

      for line in lines[(start + 1)...]
      {
         // A long section name stands alone; the rest follows on the next line.
         if let match = SECTION.start(of: line)
         {
            waiting = match.text(1)
            continue
         }

         if let match = PLACED.start(of: line)
         {
            let section = match[1] ?? waiting
            let file = match.text(4).trimmed
            let size = number(match.text(3))
            waiting = ""
            is_open = KEPT.start(of: section) != nil && size > 0 && !file.hasPrefix("*") && !file.hasPrefix("0x") &&
                      !file.contains("=")

            if is_open
            {
               pieces.append(Piece(section: section, start: number(match.text(2)), size: size, file: label(file)))
            }

            continue
         }

         waiting = ""

         if is_open, let match = MARKED.start(of: line), !match.text(2).contains("="), let piece = pieces.last
         {
            let place = number(match.text(1))

            if (piece.start..<piece.start + piece.size).contains(place)
            {
               pieces[pieces.count - 1].symbols.append((place, match.text(2).trimmed))
            }
         }
      }

      return pieces
   }

   /// A map's file: "library(member)" for a part of a library, else its path.
   private static func label(_ file: String) -> String
   {
      let path = file.trimmed.replacingOccurrences(of: "\\", with: "/")

      guard let match = MEMBER.first(in: path) else
      {
         return path
      }

      return "\(Files.name(of: String(path.dropLast(match.text(0).count))))(\(match.text(1)))"
   }

   private func count_map(_ text: String) -> [String: Int]
   {
      let owners = source_owners()
      var bytes: [String: Int] = [:]

      for piece in LinkedBytes.pieces(text)
      {
         let rest = MangledName.module(piece.section, modules) ?? owner(of: piece.file, owners)
         let end = piece.start + piece.size
         let marks = piece.symbols.sorted { ($0.start, $0.name) < ($1.start, $1.name) }
         let first = marks.first?.start ?? end

         if first > piece.start
         {
            bytes[rest, default: 0] += first - piece.start
         }

         for (index, mark) in marks.enumerated()
         {
            let next = index + 1 < marks.count ? marks[index + 1].start : end

            if next > mark.start
            {
               bytes[MangledName.module(mark.name, modules) ?? rest, default: 0] += next - mark.start
            }
         }
      }

      return bytes
   }

   /// The modules that have a source file of a name, with and without its ending.
   private func source_owners() -> [String: Set<String>]
   {
      var owners: [String: Set<String>] = [:]

      for file in Files.all_files(in: engine_sources)
      {
         let name = Files.name(of: file)

         guard let ending = LinkedBytes.SOURCE_ENDINGS.first(where: name.hasSuffix),
               let module = Files.relative(file, to: engine_sources).split(separator: "/").first else
         {
            continue
         }

         owners[name, default: []].insert(String(module))
         owners[String(name.dropLast(ending.count)), default: []].insert(String(module))
      }

      return owners
   }

   /// The module of an object file.
   private func owner(of file: String, _ owners: [String: Set<String>]) -> String
   {
      if let match = LinkedBytes.MEMBER.first(in: file)
      {
         guard file.hasPrefix(LinkedBytes.ENGINE_LIBRARY) else
         {
            return LinkedBytes.TOOLCHAIN
         }

         let member = match.text(1)
         let ending = LinkedBytes.OBJECT_ENDINGS.first(where: member.hasSuffix) ?? ""

         // Of ".cpp.o" only the object's part goes.
         let object_part = ending.lastIndex(of: ".").map { ending[$0...].count } ?? 0
         let source = String(member.dropLast(object_part))
         let stem = source.lastIndex(of: ".").flatMap { $0 == source.startIndex ? nil : String(source[..<$0]) }
            ?? source
         let found = owners[source] ?? owners[stem] ?? []
         return found.isEmpty ? LinkedBytes.GAME : found.sorted().joined(separator: "|")
      }

      let parts = file.split(separator: "/").map(String.init)

      for (folder, module) in zip(parts, parts.dropFirst())
         where folder == LinkedBytes.SOURCES && modules.contains(module)
      {
         return module
      }

      return LinkedBytes.GAME
   }
}
