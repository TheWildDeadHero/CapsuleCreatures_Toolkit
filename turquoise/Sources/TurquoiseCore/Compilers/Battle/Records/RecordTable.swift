/// A game's creature records: their layout, and the numbers their parts keep in other games (the tables of the engine's
/// tools/battlec/transfer.py).
struct RecordTable
{
   /// A role the records hold.
   struct Role
   {
      let id: Int
      let name: String

      /// Its first bit, and the bits of an element.
      let offset: Int
      let width: Int
      let count: Int

      /// What a new record holds in every element.
      let default_value: Int

      /// The number other games find it by; nil for the engine's roles, whose own numbers are the same everywhere.
      let key: Int?

      /// Whether it has an element per stat, and whether records name it with one number.
      let is_per_stat: Bool
      let is_single: Bool

      var max_value: Int { (1 << width) - 1 }
   }

   let bytes: Int
   let stat_names: [String]

   /// The number other games find each stat by.
   let stat_keys: [Int]

   /// Every role, the engine's first, in the order of their numbers.
   let roles: [Role]

   /// What a stat's values start with where another game's record has none: for each stat, by role.
   private let stat_defaults: [[String: Int]]

   init(_ battle: CompiledBattle)
   {
      let layout = battle.layout
      bytes = layout.bytes
      stat_names = battle.stats.map(\.name)
      stat_keys = battle.stats.map { RecordRoleTable.stat_key($0.transfer) }
      stat_defaults = stat_names.map { name in
         return layout.transfer_defaults[name]?.dictionary ?? [:]
      }

      let held = RecordRoleTable.ROLES.indices.filter { layout.offsets[$0] != RecordRoleTable.ROLE_ABSENT }
      let engine = held.map { id in
         let role = RecordRoleTable.ROLES[id]
         return Role(id: id, name: role.name, offset: layout.offsets[id], width: layout.widths[id],
                     count: layout.counts[id], default_value: 0, key: nil, is_per_stat: role.rule == .stat,
                     is_single: role.rule == .one)
      }
      let own = layout.custom.map { role in
         Role(id: role.id, name: role.name, offset: role.offset ?? 0, width: role.width, count: role.count,
              default_value: role.default, key: role.transfer_key, is_per_stat: false, is_single: role.count == 1)
      }
      roles = engine + own
   }

   func role(_ name: String) -> Role? { roles.first { $0.name == name } }

   /// What an element holds where another game's record has nothing for it.
   func missing_value(_ role: Role, _ element: Int) -> Int
   {
      if RecordTable.is_filled(role)
      {
         return role.max_value
      }

      return role.is_per_stat ? stat_defaults[element][role.name] ?? 0 : role.default_value
   }

   /// Whether empty elements of a role are all ones, as those of moves and names.
   static func is_filled(_ role: Role) -> Bool { role.key == nil && ["moves", "nickname"].contains(role.name) }
}
