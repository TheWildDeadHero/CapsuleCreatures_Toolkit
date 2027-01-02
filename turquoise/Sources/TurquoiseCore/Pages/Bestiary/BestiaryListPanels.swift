/// The dexes: each one's entries in its order.
final class BestiaryDexesPanel: BestiaryNamesPanel
{
   static let ENTRIES = "dex entries"

   /// The entry chosen in the dex, and the one picked to join it.
   private(set) var entry: String?
   private var missing: String?

   init(_ bestiary: Bestiary)
   {
      super.init(bestiary, Words(title: "Dexes (each its own numbering)", one: "dex",
                                 add_tip: "A new dex of every entry",
                                 remove_tip: "A bestiary keeps at least one"))
   }

   override var names: [String] { bestiary.dex_names }

   override func add() throws -> String?
   {
      guard let name = ask("Add dex", "Name of the new dex:") else
      {
         return nil
      }

      try bestiary.add_dex(name)
      return name
   }

   override func rename(_ name: String, to new: String) throws { try bestiary.rename_dex(name, to: new) }

   override func remove(_ name: String) throws { try bestiary.remove_dex(name) }

   override func move(_ name: String, by delta: Int) throws { _ = try bestiary.move_dex(name, by: delta) }

   override func forget_form() { (entry, missing) = (nil, nil) }

   override func settings_view() -> Node
   {
      guard let name = chosen, let dex = try? bestiary.dex(name), let listed = try? bestiary.dex_entries(name) else
      {
         return .column()
      }

      let outside = bestiary.entry_keys.filter { !listed.contains($0) }
      entry = entry.flatMap { listed.contains($0) ? $0 : nil }
      missing = BestiaryPanel.settled(missing, in: outside)
      let species = Dictionary(bestiary.entries.map { ($0["key"].words, $0.text("species") ?? "") }) { $1 }
      let list = EntryList(listed.enumerated().map { ListEntry($1, "\($0 + 1). \($1)", detail: species[$1] ?? "") },
                           selected: entry) { [self] in
         entry = $0
         refresh()
      }
      let has_entry = entry != nil
      let follows = dex.text("entries") == BestiaryFormat.HABITAT_ENTRIES
      return .column(
         .check("Numbers every entry, in the bestiary's order", Bestiary.is_all(dex["entries"])) { [self] is_all in
            attempt("Dex \(name)") { try bestiary.set_dex(name, is_all ? nil : listed) }
         },
         scope(dex).map { .label($0 + (follows ? " It numbers the entries that live there." : ""), .muted) },
         Node(.list(list)).with(key: BestiaryDexesPanel.ENTRIES, fills: true),
         .row(Node.choice("Outside the dex", outside, missing) { [self] in
                 missing = $0
                 refresh()
              }.with(enabled: !outside.isEmpty, fills: true),
              button("Add to dex", "Numbers it after the chosen entry", enabled: missing != nil) { [self] in
                 missing.map { join(name, $0, listed) }
              }),
         .row(button("Up", "Its number in this dex", enabled: has_entry) { [self] in move_entry(name, by: -1) }
                 .with(key: "entry up"),
              button("Down", enabled: has_entry) { [self] in move_entry(name, by: 1) }.with(key: "entry down"),
              button("Take out", "This dex no longer numbers it", enabled: has_entry) { [self] in
                 entry.map { key in _ = attempt("Take out of dex") { try bestiary.remove_from_dex(name, key) } }
              }))
   }

   /// The level of the worlds tree a dex is for, in words, or nil.
   private func scope(_ dex: JsonObject) -> String?
   {
      let scope = dex.child("scope")?.entries.map { "\($0) \($1.words)" } ?? []
      return scope.isEmpty ? nil : "This dex is for the \(scope.joined(separator: ", "))."
   }

   private func join(_ dex: String, _ key: String, _ listed: [String])
   {
      let place = BestiaryPanel.place(after: entry, in: listed)

      if attempt("Add to dex", { try bestiary.add_to_dex(dex, key, at: place) })
      {
         entry = key
         refresh()
      }
   }

   private func move_entry(_ dex: String, by delta: Int)
   {
      entry.map { key in _ = attempt("Move in dex") { try bestiary.move_in_dex(dex, key, by: delta) } }
   }
}

/// The areas: each one's maps, ticked in a list of the world's maps.
final class BestiaryAreasPanel: BestiaryNamesPanel
{
   static let MAPS = "area maps"

   private static let UNPLACED = "! encounter tables, in no area"

   private var map: String?

   init(_ bestiary: Bestiary)
   {
      super.init(bestiary, Words(title: "Areas (groups of the world's maps)", one: "area",
                                 add_tip: "A new area without maps",
                                 rename_tip: "Values and overrides follow", remove_tip: "Overrides drop it"))
   }

   override var names: [String] { bestiary.area_names }

   override func add() throws -> String?
   {
      guard let name = ask("Add area", "Name of the new area:") else
      {
         return nil
      }

      try bestiary.add_area(name)
      return name
   }

   override func rename(_ name: String, to new: String) throws { _ = try bestiary.rename_area(name, to: new) }

   override func remove(_ name: String) throws { try bestiary.remove_area(name) }

   override func move(_ name: String, by delta: Int) throws { _ = try bestiary.move_area(name, by: delta) }

   override func settings_view() -> Node
   {
      let name = chosen
      let ours = Set(name.flatMap { try? bestiary.area($0).texts("maps") } ?? [])
      let areas = bestiary.areas_of_maps
      let unplaced = bestiary.unplaced_maps
      let flagged = Set(unplaced)
      let entries = bestiary.map_names.map { map in
         let others = (areas[map] ?? []).filter { $0 != name }
         return ListEntry(map, map, detail: flagged.contains(map) ? BestiaryAreasPanel.UNPLACED : "",
                          style: flagged.contains(map) ? .warning : .normal,
                          tip: others.isEmpty ? nil : "also in \(others.joined(separator: ", "))",
                          ticked: name == nil ? nil : ours.contains(map))
      }
      let list = EntryList(entries, selected: map, tick: { [self] map, is_in in
         name.map { area in _ = attempt("Area \(area) maps") { try bestiary.set_area_map(area, map, is_in) } }
      }, select: { [self] in
         map = $0
         refresh()
      })
      return .column(
         .label("The chosen area's maps"),
         Node(.list(list)).with(key: BestiaryAreasPanel.MAPS,
                                tip: "Tick the maps of the chosen area. A map marked with ! has encounter tables but " +
                                     "is in no area: its species are left out of every habitat", fills: true),
         unplaced.isEmpty ? nil : .label("Maps with encounter tables in no area: \(unplaced.joined(separator: ", "))",
                                         .warning))
   }
}
