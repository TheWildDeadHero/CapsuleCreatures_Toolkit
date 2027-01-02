/// The habitat's spawn-rarity tiers, the most common first: each a name and the least share of a table it needs.
final class BestiaryTiersPanel: BestiaryPanel
{
   static let TABLE = "tiers"

   private static let SHARE_HINT = "20%, 1/5, 0.2 or 0"

   private(set) var chosen: String?

   override func view() -> Node
   {
      let tiers = bestiary.tiers
      let names = bestiary.tier_names
      chosen = chosen.flatMap { names.contains($0) ? $0 : nil }
      let rows = tiers.enumerated().map { place, tier in
         [DataTable.Cell(tier["name"].words, swatch: HabitatMap.color(place)),
          DataTable.Cell(BestiaryText.format(share: tier["min"]))]
      }
      let table = DataTable([DataTable.Column("Tier", .text), DataTable.Column("From (least share of a table)", .text)],
                            rows, selected: chosen.flatMap { names.firstIndex(of: $0) }, select: { [self] in
         chosen = names[$0]
         refresh()
      }, commit: { [self] row, column, text in
         set(names[row], name: column == 0 ? text : nil, share: column == 0 ? nil : text)
      })
      let has_habitat = bestiary.function(.habitat) != nil
      let has_one = chosen != nil
      let note = !has_habitat ? "The bestiary declares no habitat function."
         : tiers.isEmpty ? "No tiers: the habitat's records carry none (Add tier...)." : nil
      return .column(
         .label("Spawn-rarity tiers, most common first. A species' share of a table is its weight over the table's " +
                "(its best over the conditions its entries need; the best of the area's tables by one method). " +
                "Shares: \(BestiaryTiersPanel.SHARE_HINT).", .muted),
         Node(.table(table)).with(key: BestiaryTiersPanel.TABLE, fills: true),
         .row(button("Add tier...", "A tier after the last (the rarest)", enabled: has_habitat) { [self] in add() },
              button("Remove", enabled: has_one) { [self] in
                 chosen.map { name in _ = attempt("Remove tier") { try bestiary.remove_tier(name) } }
              },
              button("Up", "More common", enabled: has_one) { [self] in move(by: -1) },
              button("Down", "Rarer", enabled: has_one) { [self] in move(by: 1) },
              button("Clear", "No tiers: the records have none", enabled: !tiers.isEmpty) { [self] in
                 attempt("Clear tiers") { _ = try bestiary.clear_tiers() }
              }),
         note.map { .label($0, .muted) })
   }

   private func add()
   {
      guard let name = ask("Add tier", "Tier name:"),
            let share = ask("Add tier", "Least share of a table for \(name) (\(BestiaryTiersPanel.SHARE_HINT)):",
                            start: "0") else
      {
         return
      }

      if attempt("Add tier", { try bestiary.add_tier(name, try BestiaryText.share(share)) })
      {
         chosen = name
         refresh()
      }
   }

   private func set(_ tier: String, name: String?, share: String?)
   {
      if attempt("Tier \(tier)", {
            try bestiary.set_tier(tier, to: name, try share.map(BestiaryText.share) ?? .null)
         }), let name, chosen == tier
      {
         chosen = name.trimmed
         refresh()
      }
   }

   private func move(by delta: Int)
   {
      chosen.map { name in _ = attempt("Move tier") { try bestiary.move_tier(name, by: delta) } }
   }
}
