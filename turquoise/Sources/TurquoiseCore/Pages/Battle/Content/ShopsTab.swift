/// The shops and what each sells, at the items' own prices.
final class ShopsTab: BattlePanel
{
   /// The keys of the page's controls.
   enum Key
   {
      static let SHOPS = "shops"
      static let ITEMS = "shop_items"
      static let ADD = "add_shop_item"
      static let REMOVE = "remove_shop_item"
   }

   private static let SHOPS_WIDTH = 260.0

   private var shop: String?
   private var item_row: Int?
   private var item: String?

   override var id: String { "shops" }
   override var title: String { "Shops" }

   override func pick(_ entry: String) -> Bool
   {
      guard ShopEdits.names(project).contains(entry) else
      {
         return false
      }

      (shop, item_row) = (entry, nil)
      refresh()
      return true
   }

   override func view() -> Node
   {
      let names = ShopEdits.names(project)
      shop = BattlePanel.kept(shop, in: names)
      let is_picked = shop != nil
      let list = EntryList(names.map { ListEntry($0, $0) }, selected: shop) { [weak self] in _ = self?.pick($0) }

      return .split(is_horizontal: true,
         .column(.label("Shops", .heading),
                 Node(.list(list)).with(key: Key.SHOPS, fills: true),
                 .row(.button("New…") { [weak self] in self?.add() },
                      .button("Rename…") { [weak self] in self?.rename() }.with(enabled: is_picked),
                      .button("Delete") { [weak self] in self?.remove() }.with(enabled: is_picked)))
            .with(width: ShopsTab.SHOPS_WIDTH),
         .column(item_rows, compile_line).with(fills: true))
   }

   private var sold: [String] { ShopEdits.shops(project).first { $0.name == shop }?.items ?? [] }

   private var item_rows: Node
   {
      let sold = sold
      let items = project.names_of("items")
      item = BattlePanel.kept(item, in: items)
      item_row = item_row.flatMap { sold.indices.contains($0) ? $0 : nil }

      // An item the shop names but the data lacks has no price; the compiler tells about it.
      let entries = sold.enumerated().map { place, name in
         ListEntry(String(place), name,
                   detail: (try? InventoryEdits.fields(project, of: name).price).map { String($0) } ?? "?")
      }
      let list = EntryList(entries, selected: item_row.map { String($0) }) { [weak self] in
         self?.item_row = Int($0)
         self?.refresh()
      }

      return .column(
         .label("Sells (at the items' prices)", .heading),
         Node(.list(list)).with(key: Key.ITEMS, fills: true),
         .row(.choice("Item", items, item) { [weak self] in
                 self?.item = $0
                 self?.refresh()
              },
              .button("Add") { [weak self] in self?.add_item() }
                 .with(key: Key.ADD, enabled: shop != nil && item != nil),
              .button("Remove") { [weak self] in self?.remove_item(sold) }
                 .with(key: Key.REMOVE, enabled: item_row != nil))).with(fills: true)
   }

   // -- changes -------------------------------------------------------------------------------------------------------

   private func add()
   {
      if let name = ask("New shop")
      {
         change("Add shop")
         {
            try ShopEdits.add(project, name)
            shop = name
         }
      }
   }

   private func rename()
   {
      if let old = shop, let new = ask("Rename shop", "New name:", start: old), new != old
      {
         change("Rename shop")
         {
            try ShopEdits.rename(project, old, to: new)
            shop = new
         }
      }
   }

   private func remove()
   {
      if let shop
      {
         change("Remove shop") { try ShopEdits.remove(project, shop) }
      }
   }

   private func add_item()
   {
      if let shop, let item
      {
         change("Shop item") { try ShopEdits.add_item(project, shop, item) }
      }
   }

   private func remove_item(_ sold: [String])
   {
      if let shop, let row = item_row
      {
         change("Shop item") { try ShopEdits.remove_item(project, shop, sold[row]) }
      }
   }
}
