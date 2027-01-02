import Foundation

/// A save made by hand to try the game with (Content > Test save): a bag, boxes, nurseries, step counters and the
/// game's own block. It is a file of its own beside the battle data, saved at every change.
public final class TestSave
{
   static let SCHEMA = "capsule.testsave/1"
   private static let FOLDER = "testsaves"
   private static let ENDING = ".json"
   private static let POCKETS_KEY = "pockets"
   private static let ITEM_KEY = "item"
   private static let COUNT_KEY = "count"

   public let document: Document
   let project: BattleProject

   var data: JsonObject { document.data }

   private init(_ document: Document, _ project: BattleProject)
   {
      self.document = document
      self.project = project
   }

   // -- files --------------------------------------------------------------------------------------------------------

   /// Where the game's test saves are.
   public static func folder(_ project: BattleProject) -> String
   {
      return Files.join(BenchScenario.game_folder(project), FOLDER)
   }

   /// The files of the game's test saves.
   public static func paths(_ project: BattleProject) -> [String]
   {
      let folder = folder(project)
      let names = (try? FileManager.default.contentsOfDirectory(atPath: folder)) ?? []
      return names.filter { $0.hasSuffix(ENDING) }.sorted().map { Files.join(folder, $0) }
   }

   /// The names of a game's test saves, as `open` takes them.
   public static func names(_ project: BattleProject) -> [String]
   {
      return paths(project).map { String(Files.name(of: $0).dropLast(ENDING.count)) }
   }

   /// Writes an empty test save with a plain name.
   public static func create(_ project: BattleProject, _ name: String) throws -> TestSave
   {
      let given = name.trimmed
      let stem = given.hasSuffix(ENDING) ? String(given.dropLast(ENDING.count)) : given

      guard !stem.isEmpty, !stem.contains("/"), !stem.hasPrefix(".") else
      {
         throw DocumentError("\(JsonText.repr(name)): a test save's name is a plain file name (no folders)")
      }

      let path = Files.join(folder(project), stem + ENDING)

      guard !Files.exists(path) else
      {
         throw DocumentError("\(Files.name(of: path)) already exists")
      }

      let data = JsonObject([("schema", .string(SCHEMA)), (POCKETS_KEY, .object(JsonObject()))])
      let document = try Document(data: data, path: path, schema: SCHEMA)
      try document.save()
      return TestSave(document, project)
   }

   /// Opens one of the game's test saves by its name, or any by its path.
   public static func open(_ project: BattleProject, _ name: String) throws -> TestSave
   {
      let file = name.contains(".") ? name : name + ENDING
      let path = name.contains("/") ? name : Files.join(folder(project), file)
      return TestSave(try Document.open(path, schema: SCHEMA), project)
   }

   /// Makes a change and saves the file; a refused change leaves both as they were.
   public func change<Value>(_ label: String, _ changes: () throws -> Value) throws -> Value
   {
      var value: Value?
      try document.edit(label) { value = try changes() }
      try document.save()
      return value!
   }

   /// The members of an object that may be missing.
   static func members(of object: JsonObject?) -> [(String, Json)] { object.map { Array($0.entries) } ?? [] }

   // -- the bag ------------------------------------------------------------------------------------------------------

   /// A slot of a pocket.
   public struct Slot
   {
      public let item: String?
      public let count: Int?
   }

   private var pockets: [(name: String, slots: [JsonObject])]
   {
      return TestSave.members(of: data.child(TestSave.POCKETS_KEY)).compactMap { name, slots in
         slots.array.map { (name, $0.items.compactMap(\.object)) }
      }
   }

   /// The bag by pocket.
   public var bag: OrderedMap<String, [Slot]>
   {
      return OrderedMap(pockets.map { name, slots in
         (name, slots.map { Slot(item: $0[TestSave.ITEM_KEY].text, count: $0.integer(TestSave.COUNT_KEY)) })
      })
   }

   /// Puts items into their pocket. Call inside `change`.
   /// - Returns: how many the bag then has.
   @discardableResult
   public func put(_ item: String, _ count: Int) throws -> Int
   {
      guard let name = try InventoryEdits.fields(project, of: item).pocket else
      {
         throw DocumentError("\(JsonText.repr(item)) has no pocket (it cannot go into the bag)")
      }

      guard count >= 1 else
      {
         throw DocumentError("a count is 1 or more (got \(count))")
      }

      guard let pocket = PocketEdits.rows(project).first(where: { $0.name == name }) else
      {
         throw DocumentError("no pocket \(JsonText.repr(name))")
      }

      let slots = data.child_or_new(TestSave.POCKETS_KEY).array_or_new(name)
      let slot = slots.items.compactMap(\.object).first { $0[TestSave.ITEM_KEY].text == item }
      let total = (slot?.integer(TestSave.COUNT_KEY) ?? 0) + count

      guard total <= pocket.quantity_max else
      {
         throw DocumentError("\(name) holds at most \(pocket.quantity_max) of one item")
      }

      if let slot
      {
         slot[TestSave.COUNT_KEY] = .int(total)
         return total
      }

      guard slots.count < pocket.capacity else
      {
         throw DocumentError("\(name) is full (\(pocket.capacity) slots)")
      }

      slots.append(.object(JsonObject([(TestSave.ITEM_KEY, .string(item)), (TestSave.COUNT_KEY, .int(count))])))
      return total
   }

   /// Takes items out of the bag, all of them without a count. Call inside `change`.
   /// - Returns: how many are left.
   @discardableResult
   public func take(_ item: String, _ count: Int? = nil) throws -> Int
   {
      for (_, value) in TestSave.members(of: data.child(TestSave.POCKETS_KEY))
      {
         guard let slots = value.array, let place = slots.items.firstIndex(where: {
            $0.object?[TestSave.ITEM_KEY].text == item
         }), let slot = slots.items[place].object else
         {
            continue
         }

         let held = slot.integer(TestSave.COUNT_KEY) ?? 0
         let left = count.map { held - $0 } ?? 0

         guard left >= 0 else
         {
            throw DocumentError("the save holds \(held) \(item)")
         }

         if left == 0
         {
            slots.items.remove(at: place)
         }
         else
         {
            slot[TestSave.COUNT_KEY] = .int(left)
         }

         return left
      }

      throw DocumentError("the save holds no \(JsonText.repr(item))")
   }

   // -- checking -----------------------------------------------------------------------------------------------------

   private func bag_problems() throws -> [String]
   {
      let items = Set(project.names_of("items"))
      let rows = Dictionary(PocketEdits.rows(project).map { ($0.name, $0) }, uniquingKeysWith: { $1 })
      var problems: [String] = []

      for (name, slots) in pockets
      {
         guard let pocket = rows[name] else
         {
            problems.append("no pocket \(JsonText.repr(name))")
            continue
         }

         if slots.count > pocket.capacity
         {
            problems.append("\(name): \(slots.count) items, \(pocket.capacity) slots")
         }

         for slot in slots
         {
            let (item, count) = (slot[TestSave.ITEM_KEY], slot[TestSave.COUNT_KEY])

            if let known = item.text, items.contains(known)
            {
               let own = try InventoryEdits.fields(project, of: known).pocket

               if own != name
               {
                  problems.append("\(name): \(known) belongs in \(own ?? "no pocket")")
               }
            }
            else
            {
               problems.append("\(name): unknown item \(JsonText.repr(item))")
            }

            if count.integer.map({ $0 >= 1 && $0 <= pocket.quantity_max }) != true
            {
               problems.append("\(name): \(item.words) x\(count.words) (1-\(pocket.quantity_max))")
            }
         }
      }

      return problems
   }

   /// What the battle data refuses in the save.
   public func problems() throws -> [String]
   {
      let creatures = box_problems() + (try counter_problems()) + (try nursery_problems())
      return try bag_problems() + creatures + GameBlock.problems(data)
   }
}
