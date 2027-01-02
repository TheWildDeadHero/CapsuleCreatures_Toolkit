/// A save file as the engine writes it: a header, a table of sections, and their bytes. A medium holds several copies;
/// the one with the highest number is the newest.
struct SaveImage
{
   /// The engine's sections, in the order of their numbers, with the version of each.
   static let SECTIONS = [("bag", 2), ("party", 1), ("boxes", 1), ("script", 1), ("nursery", 1), ("game", 1),
                          ("clock", 2), ("plots", 1), ("stats", 1), ("dex", 1), ("bestiary", 1), ("contacts", 1)]
   private static let MAGIC: UInt32 = 0x56534343
   private static let VERSION = 3
   private static let HEADER_BYTES = 32
   private static let ENTRY_BYTES = 12
   private static let RESERVED_BYTES = 12

   /// Where the header keeps its fields.
   private static let (COUNT_AT, SEQUENCE_AT, SIZE_AT, CHECKSUM_AT, TAIL_AT) = (6, 8, 12, 16, 20)

   /// Where an entry of the table keeps them.
   private static let (VERSION_AT, LENGTH_AT, SUM_AT) = (1, 4, 8)

   /// Copies start at multiples of this.
   private static let ALIGNMENT = 4

   let sequence: Int

   /// The bytes of the sections it has, by their names.
   var sections: [String: [UInt8]]

   /// The versions of the sections that are not in the usual one.
   private var versions: [String: Int]

   init(sequence: Int, sections: [String: [UInt8]], versions: [String: Int] = [:])
   {
      self.sequence = sequence
      self.sections = sections
      self.versions = versions
   }

   /// Reads a copy at the start of some bytes; nil: they hold none, or a damaged one.
   init?(_ bytes: ArraySlice<UInt8>)
   {
      let start = bytes.startIndex

      func number(_ at: Int) -> Int { SaveImage.number(bytes, start + at) }

      guard bytes.count >= SaveImage.HEADER_BYTES, number(0) == Int(SaveImage.MAGIC),
            bytes.count >= SaveImage.HEADER_BYTES + number(SaveImage.SIZE_AT) else
      {
         return nil
      }

      let count = Int(bytes[start + SaveImage.COUNT_AT])
      let table = bytes.dropFirst(SaveImage.HEADER_BYTES).prefix(count * SaveImage.ENTRY_BYTES)
      let checksum = SaveChecksum(bytes.prefix(SaveImage.CHECKSUM_AT),
                                  bytes[(start + SaveImage.TAIL_AT)..<(start + SaveImage.HEADER_BYTES)], table)

      guard table.count == count * SaveImage.ENTRY_BYTES, checksum.value == UInt32(number(SaveImage.CHECKSUM_AT)) else
      {
         return nil
      }

      var rest = bytes.dropFirst(SaveImage.HEADER_BYTES + table.count)
      sequence = number(SaveImage.SEQUENCE_AT)
      sections = [:]
      versions = [:]

      for entry in stride(from: table.startIndex, to: table.endIndex, by: SaveImage.ENTRY_BYTES)
      {
         let (section, length) = (Int(bytes[entry]), SaveImage.number(bytes, entry + SaveImage.LENGTH_AT))
         let body = rest.prefix(length)
         rest = rest.dropFirst(length)

         guard SaveImage.SECTIONS.indices.contains(section), body.count == length,
               SaveChecksum(body).value == UInt32(SaveImage.number(bytes, entry + SaveImage.SUM_AT)) else
         {
            return nil
         }

         sections[SaveImage.SECTIONS[section].0] = Array(body)
         versions[SaveImage.SECTIONS[section].0] = Int(bytes[entry + SaveImage.VERSION_AT])
      }
   }

   /// The newest whole copy in a save file, or nil.
   static func newest(in file: [UInt8]) -> SaveImage?
   {
      var best: SaveImage?

      for start in stride(from: 0, to: file.count, by: ALIGNMENT)
      {
         if let found = SaveImage(file[start...]), best.map({ found.sequence > $0.sequence }) ?? true
         {
            best = found
         }
      }

      return best
   }

   /// The copy as the engine writes it.
   var bytes: [UInt8]
   {
      let present = SaveImage.SECTIONS.enumerated().compactMap { index, section in
         sections[section.0].flatMap { bytes in
            bytes.isEmpty ? nil : (id: index, version: versions[section.0] ?? section.1, bytes: bytes)
         }
      }
      var (table, body): ([UInt8], [UInt8]) = ([], [])

      for section in present
      {
         table += [UInt8(section.id), UInt8(section.version), 0, 0]
         table += SaveImage.little(section.bytes.count)
         table += SaveImage.little(Int(SaveChecksum(section.bytes).value))
         body += section.bytes
      }

      var head = SaveImage.little(Int(SaveImage.MAGIC))
      head += SaveImage.little(SaveImage.VERSION, bytes: 2)
      head += [UInt8(present.count), 0]
      head += SaveImage.little(sequence)
      head += SaveImage.little(table.count + body.count)
      let tail = [UInt8](repeating: 0, count: SaveImage.RESERVED_BYTES)
      let checksum = SaveImage.little(Int(SaveChecksum(head, tail, table).value))
      return [head, checksum, tail, table, body].flatMap { $0 }
   }

   /// A number as the consoles keep it, the lowest byte first.
   static func little(_ value: Int, bytes: Int = MemoryLayout<UInt32>.size) -> [UInt8]
   {
      return (0..<bytes).map { UInt8(truncatingIfNeeded: value >> ($0 * UInt8.bitWidth)) }
   }

   static func number(_ from: some RandomAccessCollection<UInt8>, _ at: Int,
                      bytes: Int = MemoryLayout<UInt32>.size) -> Int
   {
      let values = Array(from.dropFirst(at - (from.startIndex as? Int ?? 0)).prefix(bytes))
      return values.enumerated().reduce(0) { $0 | Int($1.element) << ($1.offset * UInt8.bitWidth) }
   }
}
