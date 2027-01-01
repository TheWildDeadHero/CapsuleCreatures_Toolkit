/// An entry's habitat: what the world's encounter tables give, its override and the result; the world's maps tinted by
/// it; the tiers; and the habitat by the levels of the worlds tree.
final class BestiaryHabitatPanel: BestiaryPanel
{
   static let ENTRIES = "entries"
   static let AREAS = "areas"
   static let MAP = "map"
   static let TIERS = "tiers"
   static let LEVELS = "by level"

   private static let OVERRIDE = 2
   private static let KEPT = "-"
   private static let ADD = "add"
   private static let TAKE_OUT = "take out"
   private static let ANSWER_WIDTH = 100.0
   private static let LEVEL_WIDTH = 110.0
   private static let SWATCH = 12

   private static let TABS = [Tabs.Tab(AREAS, "Areas"), Tabs.Tab(MAP, "Map"), Tabs.Tab(TIERS, "Tiers"),
                              Tabs.Tab(LEVELS, "By level")]

   let tiers: BestiaryTiersPanel
   private let pictures: WorldMiniMaps

   private(set) var chosen: String?
   private var part = AREAS
   private var map: String?

   /// - Parameter world: the open world, whose maps are drawn.
   init(_ bestiary: Bestiary, world: @escaping () -> World?)
   {
      tiers = BestiaryTiersPanel(bestiary)
      pictures = WorldMiniMaps(world)
      super.init(bestiary)
      tiers.on_status = { [weak self] in self?.say($0) }
      tiers.on_change = { [weak self] in self?.refresh() }
   }

   override var inner_panels: [Panel] { [tiers] }

   override func view() -> Node
   {
      chosen = BestiaryPanel.settled(chosen, in: bestiary.entry_keys)
      let list = EntryList(entry_list, selected: chosen) { [self] in choose($0) }
      let view = chosen.flatMap { try? bestiary.habitat($0) }
      return Node.split(is_horizontal: true, listing("Entries", BestiaryHabitatPanel.ENTRIES, list),
                        .column(Node(.tabs(Tabs(BestiaryHabitatPanel.TABS, selected: part,
                                                content: content(view).with(key: part, fills: true))
                                { [self] in
                                   part = $0
                                   refresh()
                                })).with(fills: true),
                                note(view).map { .label($0, .warning) }).with(fills: true)).with(fills: true)
   }

   func choose(_ key: String)
   {
      chosen = key
      refresh()
   }

   /// Why there is no habitat, or nil.
   private func note(_ view: Bestiary.HabitatView?) -> String?
   {
      guard chosen != nil, view == nil else
      {
         return nil
      }

      return bestiary.function(.habitat) == nil
         ? "The bestiary declares no habitat function (Add habitat function above the tabs)."
         : "Not computed: \(bestiary.error ?? "")"
   }

   private func content(_ view: Bestiary.HabitatView?) -> Node
   {
      switch part
      {
         case BestiaryHabitatPanel.MAP: return map_view(view)
         case BestiaryHabitatPanel.TIERS: return tiers.view()
         case BestiaryHabitatPanel.LEVELS: return levels_view(view)
         default: return areas_view(view)
      }
   }

   // -- areas --------------------------------------------------------------------------------------------------------

   /// "meadow (walk: common; requires night)".
   static func words(_ record: Bestiary.HabitatRecord) -> String
   {
      let ways = record.methods.enumerated().map { i, method in
         record.tiers.isEmpty ? method : "\(method): \(record.tiers[i])"
      }
      let need = record.conditions.isEmpty ? "" : "; requires \(record.conditions.joined(separator: ", "))"
      return "\(record.area) (\(ways.isEmpty ? "added" : ways.joined(separator: ", "))\(need))"
   }

   /// "walk: common 100%".
   static func rarity(_ record: Bestiary.HabitatRecord) -> String
   {
      return zip(record.methods, record.shares).enumerated().map { i, way in
         let tier = record.tiers.isEmpty ? "" : "\(record.tiers[i]) "
         return "\(way.0): \(tier)\(BestiaryText.percent(way.1))"
      }.joined(separator: ", ")
   }

   private func areas_view(_ view: Bestiary.HabitatView?) -> Node
   {
      let areas = view == nil ? [] : bestiary.area_names
      let computed = Dictionary((view?.computed ?? []).map { ($0.area, $0) }) { $1 }
      let final = Set((view?.records ?? []).map(\.area))
      let choices = [BestiaryHabitatPanel.KEPT, BestiaryHabitatPanel.ADD, BestiaryHabitatPanel.TAKE_OUT]
      let columns = [DataTable.Column("Area"), DataTable.Column("Computed from the tables"),
                     DataTable.Column("Override", .choice(choices), width: BestiaryHabitatPanel.ANSWER_WIDTH),
                     DataTable.Column("In the habitat", width: BestiaryHabitatPanel.ANSWER_WIDTH),
                     DataTable.Column("Rarity")]
      let rows = areas.map { area in
         let record = computed[area]
         let need = record?.conditions.joined(separator: ", ") ?? ""
         let override = view?.added.contains(area) == true ? BestiaryHabitatPanel.ADD
            : view?.removed.contains(area) == true ? BestiaryHabitatPanel.TAKE_OUT : BestiaryHabitatPanel.KEPT
         return [area, (record?.methods.joined(separator: ", ") ?? "") + (need.isEmpty ? "" : "; requires \(need)"),
                 override, final.contains(area) ? DataTable.TICKED : "", record.map(BestiaryHabitatPanel.rarity) ?? ""]
            .map { DataTable.Cell($0) }
      }
      let table = DataTable(columns, rows, commit: { [self] row, column, text in
         if column == BestiaryHabitatPanel.OVERRIDE
         {
            set_override(areas[row], text)
         }
      })
      return .column(
         .label("Areas: the methods and conditions the world's encounter tables give, the entry's override (add: " +
                "gifts, events, roaming; take out), the result and each method's spawn-rarity tier and share", .muted),
         Node(.table(table)).with(key: BestiaryHabitatPanel.AREAS + " table", fills: true),
         Node.check("Hidden (the game shows the habitat as unknown)", view?.is_hidden == true) { [self] is_hidden in
            chosen.map { key in
               _ = attempt("\(key) habitat") { try bestiary.set_override(key, is_hidden: is_hidden) }
            }
         }.with(enabled: view != nil),
         view.map { .label(result($0, final)) })
   }

   /// The habitat the game reads, and its maps.
   private func result(_ view: Bestiary.HabitatView, _ final: Set<String>) -> String
   {
      guard !view.is_hidden else
      {
         return "Habitat: hidden"
      }

      let records = view.records.map(BestiaryHabitatPanel.words).joined(separator: ", ")
      let maps = bestiary.areas.filter { final.contains($0["name"].words) }.flatMap { $0.texts("maps") }.distinct()
      return "Habitat: \(records.isEmpty ? "none" : records)" +
             (maps.isEmpty ? "" : "\nMaps: \(maps.joined(separator: ", "))")
   }

   private func set_override(_ area: String, _ choice: String)
   {
      guard let chosen else
      {
         return
      }

      attempt("\(chosen) habitat")
      {
         try bestiary.set_override(chosen, add: choice == BestiaryHabitatPanel.ADD ? [area] : [],
                                   remove: choice == BestiaryHabitatPanel.TAKE_OUT ? [area] : [],
                                   clear: choice == BestiaryHabitatPanel.KEPT ? [area] : [])
      }
   }

   // -- the map ------------------------------------------------------------------------------------------------------

   private static func legend(_ color: Color8, _ text: String) -> [Node]
   {
      return [Node(.picture(PixelPicture(PixelImage(w: SWATCH, h: SWATCH, fill: color)))), .label(text)]
   }

   private func map_view(_ view: Bestiary.HabitatView?) -> Node
   {
      let names = bestiary.map_names
      let tiers = bestiary.tier_names
      let tints = view == nil ? OrderedMap() : chosen.flatMap { try? bestiary.map_tints($0) } ?? OrderedMap()
      pictures.draw(names, host) { [weak self] in self?.refresh() }
      let items = names.map { name -> Gallery.Item in
         let is_listed = tints.contains(name)
         let tier = tints[name] ?? nil
         let words = !is_listed ? "not in the habitat"
            : tier.flatMap { tiers.indices.contains($0) ? "tier \(tiers[$0])" : nil } ?? "in the habitat"
         var item = Gallery.Item(id: name, image: pictures.picture(name, is_listed: is_listed, tier: tier))
         item.tip = "\(name): \(words)"
         return item
      }
      var gallery = Gallery(items: items, selected: map, select: { [self] in
         map = $0
         refresh()
      })
      gallery.side = HabitatMap.SIDE
      gallery.has_names = true
      let legend = tiers.enumerated().flatMap { BestiaryHabitatPanel.legend(HabitatMap.color($0), $1) } +
                   BestiaryHabitatPanel.legend(HabitatMap.LISTED_COLOR, tiers.isEmpty ? "in the habitat"
                                                                        : "in the habitat, no tier (added)")
      return .column(
         Node(.gallery(gallery)).with(key: BestiaryHabitatPanel.MAP + " pictures", fills: true),
         .row(legend),
         map.flatMap { name in items.first { $0.id == name }?.tip }.map { .label($0) },
         .label((view?.is_hidden == true ? "The habitat is hidden: no map is tinted. " : "") +
                "A map is tinted by the entry's most common tier among the areas it is in; the others are dimmed.",
                .muted))
   }

   // -- by level -----------------------------------------------------------------------------------------------------

   private func levels_view(_ view: Bestiary.HabitatView?) -> Node
   {
      let levels = view == nil ? [] : chosen.flatMap { try? bestiary.habitat_levels($0) } ?? []
      let columns = [DataTable.Column("Level", width: BestiaryHabitatPanel.LEVEL_WIDTH), DataTable.Column("Name"),
                     DataTable.Column("Lives there", width: BestiaryHabitatPanel.LEVEL_WIDTH),
                     DataTable.Column("Areas under it")]
      let rows = levels.map { level in
         [level.kind.rawValue, level.name, level.lives ? DataTable.TICKED : "", level.areas.joined(separator: ", ")]
            .map { DataTable.Cell($0) }
      }
      return .column(
         Node(.table(DataTable(columns, rows))).with(key: BestiaryHabitatPanel.LEVELS + " table", fills: true),
         levels.isEmpty ? .label("The world has no worlds tree (World page > Regions), or the entry has no habitat " +
                                 "to roll up.", .muted) : nil)
   }
}

/// What each entry's species may hold when it is met without an owner; the battle data says so.
final class BestiaryHeldItemsPanel: BestiaryPanel
{
   static let ENTRIES = "entries"
   static let TABLE = "held items"

   private static let NUMBER_WIDTH = 150.0

   private(set) var chosen: String?

   override func view() -> Node
   {
      chosen = BestiaryPanel.settled(chosen, in: bestiary.entry_keys)
      let list = EntryList(entry_list, selected: chosen) { [self] in choose($0) }
      let items = chosen.flatMap { try? bestiary.held_items($0) }
      let columns = [DataTable.Column("Item"), DataTable.Column("Chance", width: BestiaryHeldItemsPanel.NUMBER_WIDTH),
                     DataTable.Column("Share of the draw", width: BestiaryHeldItemsPanel.NUMBER_WIDTH)]
      let rows = (items ?? []).map { item in
         [item.item, item.chance, "\(item.share) of \(item.out_of)"].map { DataTable.Cell($0) }
      }
      return Node.split(
         is_horizontal: true, listing("Entries", BestiaryHeldItemsPanel.ENTRIES, list),
         .column(.label("Unowned held items: what a creature of the entry's species holds when met without an owner " +
                        "(the battle data's species, Held items (unowned))", .muted),
                 Node(.table(DataTable(columns, rows))).with(key: BestiaryHeldItemsPanel.TABLE, fills: true),
                 note(items).map { .label($0, .muted) }).with(fills: true)).with(fills: true)
   }

   func choose(_ key: String)
   {
      chosen = key
      refresh()
   }

   private func note(_ items: [Bestiary.HeldItem]?) -> String?
   {
      guard chosen != nil else
      {
         return nil
      }

      guard bestiary.function(.held_items) != nil else
      {
         return "The bestiary declares no held items function (Add held items function above the tabs)."
      }

      guard let items else
      {
         return "Not computed: \(bestiary.error ?? "")"
      }

      return items.isEmpty ? "The entry's species lists no unowned held items (or it has no species)." : nil
   }
}
