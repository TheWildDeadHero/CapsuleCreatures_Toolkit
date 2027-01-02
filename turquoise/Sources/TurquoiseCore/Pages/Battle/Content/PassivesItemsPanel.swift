/// Content > Passives / Items: what creatures have and hold, and the shops that sell items. Each is a tab with a page
/// of its own.
final class PassivesItemsPanel: BattlePanel
{
   enum Tab: String
   {
      case passives, items, shops
   }

   private var tab = Tab.passives

   private let passives: PassivesTab
   private let items: ItemsTab
   private let shops: ShopsTab

   required init(_ project: BattleProject)
   {
      (passives, items, shops) = (PassivesTab(project), ItemsTab(project), ShopsTab(project))
      super.init(project)

      for page in pages
      {
         page.on_status = { [weak self] in self?.say($0) }
         page.on_edit = { [weak self] in self?.on_edit() }
         page.on_show = { [weak self] in self?.on_show($0, $1) ?? false }
      }
   }

   private var pages: [BattlePanel] { [passives, items, shops] }

   /// The chosen tab's page.
   private var shown: BattlePanel
   {
      switch tab
      {
         case .passives: return passives
         case .items: return items
         case .shops: return shops
      }
   }

   override var id: String { "passives_items" }
   override var title: String { "\(word("passive", many: true)) / \(word("item", many: true))" }
   override var inner_panels: [Panel] { pages }
   override var document: Document { shown.document }

   /// Takes "passives:NAME" or "items:NAME", a tab's name, or the name of a passive or an item.
   override func pick(_ entry: String) -> Bool
   {
      let parts = entry.split(separator: ":", maxSplits: 1).map(String.init)

      if let wanted = Tab(rawValue: parts.first ?? "")
      {
         tab = wanted
         refresh()
         return parts.count < 2 || shown.pick(parts[1])
      }

      guard let wanted = [Tab.passives, .items].first(where: { project.names_of($0.rawValue).contains(entry) }) else
      {
         return false
      }

      tab = wanted
      refresh()
      return shown.pick(entry)
   }

   override func view() -> Node
   {
      let tabs = [Tabs.Tab(Tab.passives.rawValue, word("passive", many: true)),
                  Tabs.Tab(Tab.items.rawValue, word("item", many: true)), Tabs.Tab(Tab.shops.rawValue, "Shops")]
      let content = Node(.embedded(shown)).with(key: tab.rawValue, fills: true)

      return Node(.tabs(Tabs(tabs, selected: tab.rawValue, content: content) { [weak self] in
         self?.tab = Tab(rawValue: $0) ?? .passives
         self?.refresh()
      })).with(fills: true)
   }
}

/// What passives and items have in common: whether the battle shows them, the points they change, and what names them.
class HolderTab: EntryPanel
{
   private lazy var handlers = PointHandlerTable(self)

   func holder_rows(_ entry: JsonObject) -> [Node]
   {
      let name = picked ?? ""
      let uses = (try? BattleReferences.users(project, kind, name)) ?? []
      let owner = HolderEdits.HANDLER_LISTS[kind] ?? kind

      return [.check("Announced (the battle shows it when its logic says announce;)",
                     entry["announce"].flag != false) { [weak self] is_on in self?.set_announce(name, is_on) },
              handlers.view(kind, name),
              .row(.button("Logic…") { [weak self] in self?.open_logic("\(owner):\(name)") }
                      .with(tip: "Show its .ceffect logic on Logic > Effects"),
                   .label("Named by: \(uses.isEmpty ? "nothing" : uses.joined(separator: ", "))", .muted))]
   }

   private func set_announce(_ name: String, _ is_on: Bool)
   {
      change("Announce") { try HolderEdits.set_announce(project, kind, name, is_on) }
   }
}

/// The passives.
final class PassivesTab: HolderTab
{
   override var id: String { "passives" }
   override var kind: String { "passives" }

   override func form(_ entry: JsonObject) -> Node { .column(holder_rows(entry)) }
}
