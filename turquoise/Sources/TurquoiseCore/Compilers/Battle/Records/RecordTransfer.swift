/// A record that moves from one game to another, whose records may hold other roles and stats (the engine's
/// tools/record_transfer.py: what its export and import make of the values).
///
/// The bytes between the games are not made here: only their number, since the editor shows it.
struct RecordTransfer
{
   /// What happened to values on the way.
   enum Note: String, CaseIterable
   {
      /// A value was too high for the receiver.
      case narrowed

      /// The receiver has no place for a value.
      case dropped

      /// The sender had nothing for a value of the receiver.
      case defaulted

      /// An egg came to a game whose records have no role for eggs.
      case egg
   }

   private static let EGG_KEY = RecordRoleTable.role_key("egg")

   /// The parts of the bytes between the games.
   private static let HEADER_BYTES = 2
   private static let KEY_BYTES = 4
   private static let SHAPE_BYTES = 2
   private static let COUNT_BYTES = 1

   let record: RecordBytes
   let notes: Set<Note>

   /// The receiver's roles whose values all came with the record.
   let received: Set<String>

   /// Bytes a record of a game takes on the way.
   static func size(_ table: RecordTable) -> Int
   {
      let bits = table.roles.reduce(0) { $0 + $1.width * $1.count }
      let own = table.roles.count { $0.key != nil }
      let heads = HEADER_BYTES + bytes(RecordRoleTable.ROLES.count) + 2 * COUNT_BYTES
      return heads + KEY_BYTES * (own + table.stat_keys.count) + SHAPE_BYTES * table.roles.count + bytes(bits)
   }

   private static func bytes(_ bits: Int) -> Int { (bits + UInt8.bitWidth - 1) / UInt8.bitWidth }

   /// - Parameters:
   ///   - sent: the record, as the sending game holds it.
   init(_ sent: RecordBytes, from sender: RecordTable, to receiver: RecordTable)
   {
      var (record, notes): (RecordBytes, Set<Note>) = (RecordBytes(receiver), [])
      var narrowed: Set<Int> = []

      for role in receiver.roles
      {
         (0..<role.count).forEach { record.set(role, $0, receiver.missing_value(role, $0)) }
      }

      for role in sender.roles
      {
         guard let own = RecordTransfer.same(role, in: receiver) else
         {
            notes.insert(.dropped)

            if role.key == RecordTransfer.EGG_KEY, sent.value(role, 0) != 0
            {
               notes.insert(.egg)
            }

            continue
         }

         for element in 0..<role.count
         {
            let (value, is_narrowed) = RecordTransfer.fitted(sent.value(role, element), role, own)
            let place = role.is_per_stat ? receiver.stat_keys.firstIndex(of: sender.stat_keys[element]) : element

            guard let place, place < own.count else
            {
               if role.is_per_stat || value != receiver.missing_value(own, element)
               {
                  notes.insert(.dropped)
               }

               continue
            }

            if is_narrowed
            {
               notes.insert(.narrowed)
               narrowed.insert(own.id)
            }

            record.set(own, place, value)
         }
      }

      let whole = receiver.roles.filter { role in
         RecordTransfer.same(role, in: sender).map { other in
            role.is_per_stat ? Set(receiver.stat_keys).isSubset(of: sender.stat_keys) : role.count <= other.count
         } ?? false
      }

      if whole.count < receiver.roles.count
      {
         notes.insert(.defaulted)
      }

      self.record = record
      self.notes = notes
      received = Set(whole.filter { !narrowed.contains($0.id) }.map(\.name))
   }

   /// The role of a game that another game's role goes to.
   private static func same(_ role: RecordTable.Role, in table: RecordTable) -> RecordTable.Role?
   {
      return table.roles.first { role.key == nil ? $0.id == role.id : $0.key == role.key }
   }

   /// A value in the receiver's width; an empty element stays empty.
   private static func fitted(_ value: Int, _ from: RecordTable.Role,
                              _ to: RecordTable.Role) -> (value: Int, is_narrowed: Bool)
   {
      if RecordTable.is_filled(to), value == from.max_value
      {
         return (to.max_value, false)
      }

      return value > to.max_value ? (to.max_value, true) : (value, false)
   }
}
