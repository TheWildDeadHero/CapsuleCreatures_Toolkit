/// The lists of items shops sell (Content > Shops). Changes run inside `BattleProject.edit`.
public enum ShopEdits
{
   private static let SHOPS_KEY = "shops"
   private static let ITEMS_KEY = "items"
   private static let NAME_KEY = "name"
   private static let NAMELESS = "a shop needs a name"

   /// A shop and what it sells.
   public struct Shop
   {
      public let name: String?
      public let items: [String]
   }

   public static func shops(_ project: BattleProject) -> [Shop]
   {
      return project.rows(SHOPS_KEY).map { Shop(name: $0.text(NAME_KEY), items: $0.array(ITEMS_KEY)?.texts ?? []) }
   }

   /// The shops' names, in the engine's order.
   public static func names(_ project: BattleProject) -> [String] { shops(project).compactMap(\.name) }

   private static func shop(_ project: BattleProject, _ name: String) throws -> JsonObject
   {
      guard let shop = project.rows(SHOPS_KEY).first(where: { $0.text(NAME_KEY) == name }) else
      {
         throw DocumentError("no shop \(JsonText.repr(name)) (shops: \(BattleEditing.listed(names(project))))")
      }

      return shop
   }

   private static func check_name(_ project: BattleProject, _ given: String, current: String? = nil) throws -> String
   {
      let name = try BattleEditing.name(given, NAMELESS)

      guard name == current || !names(project).contains(name) else
      {
         throw DocumentError("there is already a shop \(JsonText.repr(name))")
      }

      return name
   }

   public static func add(_ project: BattleProject, _ given: String) throws
   {
      let name = try check_name(project, given)

      try project.guarded {
         project.data_of(SHOPS_KEY).array_or_new(SHOPS_KEY).items.append([NAME_KEY: .string(name), ITEMS_KEY: []])
      }
   }

   /// Removes a shop; scripts that open it then no longer compile, which their page says.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      let shop = try shop(project, name)
      try project.guarded { project.data_of(SHOPS_KEY).array(SHOPS_KEY)?.items.removeAll { $0.object === shop } }
   }

   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws
   {
      let shop = try shop(project, old)
      let name = try check_name(project, given, current: old)
      try project.guarded { shop[NAME_KEY] = .string(name) }
   }

   /// Puts an item on a shop's list; the engine wants one with a price and a pocket.
   public static func add_item(_ project: BattleProject, _ name: String, _ item: String, at index: Int? = nil) throws
   {
      let shop = try shop(project, name)
      _ = try BattleEntries.entry(project, ITEMS_KEY, item)
      let items = shop.array_or_new(ITEMS_KEY)
      let place = BattleEditing.place(index, in: items.count)
      try project.guarded { items.items.insert(.string(item), at: place) }
   }

   public static func remove_item(_ project: BattleProject, _ name: String, _ item: String) throws
   {
      let items = try shop(project, name).array_or_new(ITEMS_KEY)

      guard let place = items.items.firstIndex(where: { $0.text == item }) else
      {
         throw DocumentError("shop \(JsonText.repr(name)) does not sell \(JsonText.repr(item))")
      }

      try project.guarded { _ = items.items.remove(at: place) }
   }
}
