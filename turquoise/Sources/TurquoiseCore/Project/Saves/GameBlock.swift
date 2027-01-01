import Foundation

/// The block of its own a game keeps in its saves, as a test save states it: a version, a size and the first bytes. The
/// engine loads a block only when the version and the size are the game's.
enum GameBlock
{
   static let KEY = "game"
   static let (VERSION, SIZE, BYTES) = ("version", "size", "bytes")
   static let MAX_VERSION = 0xFFFF
   private static let VERSION_BYTES = 2
   private static let HEAD_BYTES = 6
   private static let ROW_BYTES = 16
   private static let HEX = 16

   static func settings(_ save: JsonObject) -> JsonObject? { save.child(KEY) }

   static func bytes(from hex: String) throws -> [UInt8]
   {
      let digits = hex.filter { !$0.isWhitespace }.map(\.hexDigitValue)

      guard digits.count.isMultiple(of: 2), !digits.contains(nil) else
      {
         throw DocumentError("the game block's bytes are hex digits (two per byte)")
      }

      let values = digits.compactMap { $0 }
      return stride(from: 0, to: values.count, by: 2).map { UInt8(values[$0] * HEX + values[$0 + 1]) }
   }

   /// The hex digits of bytes.
   private static func hex(_ bytes: some Sequence<UInt8>, _ between: String = "") -> String
   {
      return bytes.map { String(format: "%02x", $0) }.joined(separator: between)
   }

   /// The whole block, or nil when the test save has none.
   static func block(_ save: JsonObject) throws -> [UInt8]?
   {
      guard let settings = settings(save) else
      {
         return nil
      }

      let size = settings.get(SIZE, missing: 0).truncated ?? 0
      let given = try bytes(from: settings.get(BYTES, missing: "").words)

      guard given.count <= size else
      {
         throw DocumentError("the game block holds \(given.count) bytes; its size is \(size)")
      }

      return given + [UInt8](repeating: 0, count: size - given.count)
   }

   /// Gives a test save a block. Call inside its document's `edit`.
   static func set(_ save: JsonObject, version: Int, size: Int, _ data: [UInt8] = []) throws
   {
      guard (0...MAX_VERSION).contains(version) else
      {
         throw DocumentError("a game block's version is 0-\(MAX_VERSION)")
      }

      guard size >= 1 else
      {
         throw DocumentError("a game block has 1 byte or more (the game's game_block_bytes())")
      }

      guard data.count <= size else
      {
         throw DocumentError("\(data.count) bytes do not fit a \(size)-byte block")
      }

      let used = data.lastIndex { $0 != 0 }.map { data[...$0] } ?? []
      save[KEY] = [VERSION: .int(version), SIZE: .int(size), BYTES: .string(hex(used))]
   }

   /// Writes bytes into the block. Call inside its document's `edit`.
   static func write(_ save: JsonObject, _ data: [UInt8], at offset: Int) throws
   {
      guard let settings = settings(save), var block = try block(save) else
      {
         throw DocumentError("the test save has no game block (set one first)")
      }

      guard offset >= 0, offset + data.count <= block.count else
      {
         throw DocumentError("bytes \(offset)-\(offset + data.count - 1) are past the \(block.count)-byte block")
      }

      block.replaceSubrange(offset..<(offset + data.count), with: data)
      try set(save, version: settings[VERSION].truncated ?? 0, size: block.count, block)
   }

   static func clear(_ save: JsonObject) { save.remove(KEY) }

   /// What the engine would refuse.
   static func problems(_ save: JsonObject) -> [String]
   {
      guard let settings = settings(save) else
      {
         return []
      }

      var problems: [String] = []
      let (version, size) = (settings[VERSION], settings[SIZE])

      if version.integer.map((0...MAX_VERSION).contains) != true
      {
         problems.append("game: version \(JsonText.repr(version)) (0-\(MAX_VERSION))")
      }

      if size.integer.map({ $0 >= 1 }) != true
      {
         return problems + ["game: size \(JsonText.repr(size)) (1 or more bytes)"]
      }

      do
      {
         _ = try block(save)
      }
      catch
      {
         problems.append("game: \(words(for: error))")
      }

      return problems
   }

   /// Takes the block of a save the game wrote. Call inside the test save document's `edit`.
   /// - Returns: its size.
   static func read(_ save: JsonObject, from file: String) throws -> Int
   {
      let name = Files.name(of: file)

      guard let image = SaveImage.newest(in: try Files.read(file)) else
      {
         throw DocumentError("\(name) holds no engine save image")
      }

      guard let section = image.sections[KEY], section.count >= HEAD_BYTES else
      {
         throw DocumentError("\(name)'s newest copy has no Game section")
      }

      let size = SaveImage.number(section, VERSION_BYTES)
      try set(save, version: SaveImage.number(section, 0, bytes: VERSION_BYTES), size: size,
              Array(section.dropFirst(HEAD_BYTES).prefix(size)))
      return size
   }

   /// A save file's bytes with the test save's block in them.
   static func add(to image: [UInt8], _ save: JsonObject) throws -> [UInt8]
   {
      guard let settings = settings(save), let block = try block(save), !block.isEmpty else
      {
         return image
      }

      guard var found = SaveImage(image[...]) else
      {
         throw DocumentError("the engine's save image could not be read back")
      }

      found.sections[KEY] = SaveImage.little(settings[VERSION].truncated ?? 0, bytes: VERSION_BYTES) +
         SaveImage.little(block.count) + block
      return found.bytes
   }

   /// The block in rows, each with the place of its first byte.
   static func rows(_ save: JsonObject) throws -> [(offset: Int, bytes: String)]
   {
      let block = try block(save) ?? []
      return stride(from: 0, to: block.count, by: ROW_BYTES).map { ($0, hex(block[$0...].prefix(ROW_BYTES), " ")) }
   }

   /// The block in a line, or nil when there is none.
   static func summary(_ save: JsonObject) -> String?
   {
      guard let settings = settings(save) else
      {
         return nil
      }

      do
      {
         let block = try block(save) ?? []
         let used = block.lastIndex { $0 != 0 }.map { $0 + 1 } ?? 0
         return "game block: version \(settings[VERSION].words), \(block.count) bytes (\(used) up to the last " +
                "non-zero byte)"
      }
      catch
      {
         return "game block: \(words(for: error))"
      }
   }
}
