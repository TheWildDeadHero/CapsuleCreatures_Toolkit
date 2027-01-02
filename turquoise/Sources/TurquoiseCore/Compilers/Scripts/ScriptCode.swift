/// The byte code of one script while it is written.
final class ScriptCode
{
   /// A jump whose target is not known yet.
   struct Jump
   {
      let at: Int
      let label: String
      let node: ScriptNode?

      /// Whether it comes from a "goto", which may also name a script.
      let is_goto: Bool
   }

   private static let BYTE_BITS = 8
   private static let WORD_BYTES = 2
   private static let LONG_BYTES = 4

   private(set) var bytes: [UInt8] = []
   private(set) var jumps: [Jump] = []
   private(set) var labels: [String: Int] = [:]
   private let machine: ScriptMachine
   private let note: (String) -> Void
   private var made_labels = 0

   /// - Parameter note: hears the name of every command written.
   init(_ machine: ScriptMachine, note: @escaping (String) -> Void)
   {
      self.machine = machine
      self.note = note
   }

   /// A label no source can name.
   func new_label() -> String
   {
      made_labels += 1
      return ".L\(made_labels)"
   }

   func place(_ label: String) { labels[label] = bytes.count }

   func operation(_ name: String)
   {
      byte(number(of: name))
      note(name)
   }

   /// Puts another command where one stands.
   func replace_operation(at index: Int, _ name: String)
   {
      note(name)
      bytes[index] = UInt8(truncatingIfNeeded: number(of: name))
   }

   /// The compiler only writes commands every engine it supports has.
   private func number(of name: String) -> Int { (try? machine.number(of: name)) ?? 0 }

   func byte(_ value: Int) { write(value, 1) }
   func byte(_ value: Bool) { write(value ? 1 : 0, 1) }
   func word(_ value: Int) { write(value, ScriptCode.WORD_BYTES) }
   func long(_ value: Int) { write(value, ScriptCode.LONG_BYTES) }
   func raw(_ values: [UInt8]) { bytes += values }

   private func write(_ value: Int, _ count: Int)
   {
      bytes += (0..<count).map { UInt8(truncatingIfNeeded: value >> ($0 * ScriptCode.BYTE_BITS)) }
   }

   /// A jump's target, filled in later.
   func target(_ label: String, _ node: ScriptNode? = nil, is_goto: Bool = false)
   {
      jumps.append(Jump(at: bytes.count, label: label, node: node, is_goto: is_goto))
      word(0)
   }

   /// Fills in a jump's target.
   func set_target(_ jump: Jump, _ value: Int)
   {
      bytes[jump.at] = UInt8(truncatingIfNeeded: value)
      bytes[jump.at + 1] = UInt8(truncatingIfNeeded: value >> ScriptCode.BYTE_BITS)
   }
}
