/// The names a game's records are sent to other games under (the checks of the engine's tools/battlec/transfer.py).
enum BattleTransfer
{
   /// Checks that no two stats share a key and that the defaults name stats.
   static func check(_ layout: RecordLayout, _ stats: [BattleStats.Stat], _ where_: String) throws
   {
      let names = stats.map(\.name)

      guard stats.count == layout.stat_count else
      {
         throw ManifestError("\(where_): \(stats.count) stats, the layout was compiled for \(layout.stat_count)")
      }

      try RecordRoleTable.check_key_collisions(stats.map(\.transfer), RecordRoleTable.stat_key, "stat transfer keys",
                                           "\(where_): stats")
      let unknown = Set(layout.transfer_defaults.keys).subtracting(names).sorted()

      guard unknown.isEmpty else
      {
         throw ManifestError("\(where_): monster_layout.transfer_defaults names no stat: " +
                             "\(BattleChecks.listed(unknown)) (stats: \(BattleChecks.listed(names)))")
      }
   }
}
