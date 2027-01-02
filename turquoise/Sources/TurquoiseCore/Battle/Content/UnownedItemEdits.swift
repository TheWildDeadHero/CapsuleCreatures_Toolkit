import Foundation

/// The items creatures without an owner hold: each species' list, and the draw a battle's start makes. Changes run
/// inside `BattleProject.edit`.
public enum UnownedItemEdits
{
   private static let ITEMS_KEY = UnownedItems.UNOWNED_ITEMS_KEY
   private static let ITEM_KEY = "item"
   private static let CHANCE_KEY = "chance"
   private static let ROLL_KEY = UnownedItems.ROLL_KEY
   private static let OUT_OF_KEY = "out_of"
   private static let EMPTY_KEY = "empty"
   private static let PERCENT = 100

   /// A percentage is shown with up to two decimals; another chance is a fraction.
   private static let PERCENT_PARTS = 100

   /// The most items a species lists, and the largest draw.
   public static let MAX_ITEMS = UnownedItems.MAX_UNOWNED_ITEMS
   public static let MAX_OUT_OF = UnownedItems.MAX_OUT_OF

   /// Where the share of no item may lie in the draw; the first is the engine's own.
   public static let EMPTY_PLACES = UnownedItems.EMPTY_PLACES

   // -- reading ------------------------------------------------------------------------------------------------------

   /// A chance as a page shows it: a percentage when it has few decimals, else a fraction.
   public static func chance_text(_ value: Json) -> String
   {
      guard let odds = try? BattleChecks.odds(value, CHANCE_KEY) else
      {
         return value.words
      }

      let divisor = UnownedItems.greatest_divisor(odds.n, odds.d)
      let (part, whole) = (odds.n / divisor, odds.d / divisor)
      let parts = part * PERCENT * PERCENT_PARTS

      guard parts % whole == 0 else
      {
         return "\(part)/\(whole)"
      }

      return String(format: "%g%%", Double(parts / whole) / Double(PERCENT_PARTS))
   }

   /// A species' items in the draw's order, each with its "chance".
   public static func items(_ project: BattleProject, of species: String) throws -> [JsonObject]
   {
      return try BattleEntries.entry(project, "species", species).objects(ITEMS_KEY).map { $0.copy() }
   }

   /// A species' items as one line.
   public static func describe(_ project: BattleProject, _ species: String) throws -> String
   {
      return BattleChecks.listed(try items(project, of: species).map {
         "\($0[ITEM_KEY].words) \(chance_text($0[CHANCE_KEY]))"
      })
   }

   /// The draw's layout as the structure gives it.
   public static func roll(_ project: BattleProject) -> (out_of: Json, empty: Json)
   {
      let given = project.section(ROLL_KEY) ?? JsonObject()
      return (given[OUT_OF_KEY], given.get(EMPTY_KEY, missing: .string(EMPTY_PLACES[0])))
   }

   /// What the engine makes of every species' list; nil when none lists items, or when a list is wrong.
   public static func table(_ project: BattleProject) -> UnownedItems?
   {
      return (try? UnownedItems.table(project.merged())) ?? nil
   }

   /// The draw as one line; empty when a battle draws nothing.
   public static func draw_text(_ project: BattleProject) -> String
   {
      return table(project).map { "a draw of \($0.out_of), nothing \($0.empty_first ? "first" : "last")" } ?? ""
   }

   /// The draw explained: its outcomes and where they come from, then each species' items as ranges in its order.
   public static func draw_lines(_ project: BattleProject) -> [String]
   {
      guard let table = table(project) else
      {
         return ["No species lists unowned held items (Content > Species: Unowned items), so a battle draws nothing; " +
                 "the layout waits for them."]
      }

      let names = project.merged().objects("items").map { $0["name"].text ?? "" }
      let source = roll(project).out_of.is_null ? "the least common multiple of the chances" : "given"
      let first = "At a battle's start, each unowned battler holding nothing draws once: 0 to \(table.out_of - 1) " +
                  "(\(table.out_of) outcomes, \(source)); the share of no item lies " +
                  "\(table.empty_first ? "before" : "after") the items' shares."

      return [first] + table.by_species.entries.map { species, shares in
         let empty = table.out_of - shares.reduce(0) { $0 + $1.share }

         guard shares.count != 1 || empty != 0 else
         {
            return "\(species): holds \(names[shares[0].item - 1]) without a draw (its whole share)"
         }

         let nothing = ("nothing", empty)
         let items = shares.map { share in
            (names[share.item - 1] + " (\(chance_text([.int(share.share), .int(table.out_of)])))", share.share)
         }
         var place = 0
         let ranges = ((table.empty_first ? [nothing] : []) + items + (table.empty_first ? [] : [nothing]))
            .filter { $0.1 > 0 }.map { label, share in
               place += share
               return "\(place - share)-\(place - 1) \(label)"
            }
         return "\(species): \(BattleChecks.listed(ranges))"
      }
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func store(_ species: JsonObject, _ rows: [JsonObject])
   {
      species.set(ITEMS_KEY, rows.isEmpty ? .none : .some(.array(JsonArray(rows.map(Json.object)))))
   }

   /// Gives an item a chance: a new one goes last. Says whether something changed.
   @discardableResult
   public static func set_item(_ project: BattleProject, _ species: String, _ item: String,
                               chance: Json) throws -> Bool
   {
      guard project.names_of("items").contains(item) else
      {
         throw DocumentError("no item \(JsonText.repr(item))")
      }

      do
      {
         guard try BattleChecks.odds(chance, CHANCE_KEY).n > 0 else
         {
            throw DocumentError("a chance above 0 (remove the item instead)")
         }
      }
      catch
      {
         throw DocumentError(words(for: error))
      }

      let entry = try BattleEntries.entry(project, "species", species)
      var rows = try items(project, of: species)

      if let row = rows.first(where: { $0.text(ITEM_KEY) == item })
      {
         guard row[CHANCE_KEY] != chance else
         {
            return false
         }

         row[CHANCE_KEY] = chance
      }
      else
      {
         guard rows.count < MAX_ITEMS else
         {
            throw DocumentError("\(species) lists \(MAX_ITEMS) items already (the most)")
         }

         rows.append(JsonObject([(ITEM_KEY, .string(item)), (CHANCE_KEY, chance)]))
      }

      try project.guarded { store(entry, rows) }
      return true
   }

   /// Takes an item out of a species' list. Says whether it was there.
   @discardableResult
   public static func remove_item(_ project: BattleProject, _ species: String, _ item: String) throws -> Bool
   {
      let entry = try BattleEntries.entry(project, "species", species)
      let rows = try items(project, of: species)
      let kept = rows.filter { $0.text(ITEM_KEY) != item }

      guard kept.count != rows.count else
      {
         return false
      }

      try project.guarded { store(entry, kept) }
      return true
   }

   /// Moves an item in a species' list, which is the draw's order. Says whether there was room.
   @discardableResult
   public static func move_item(_ project: BattleProject, _ species: String, _ item: String,
                                by offset: Int) throws -> Bool
   {
      let entry = try BattleEntries.entry(project, "species", species)
      var rows = try items(project, of: species)

      guard let place = rows.firstIndex(where: { $0.text(ITEM_KEY) == item }),
            rows.indices.contains(place + offset) else
      {
         return false
      }

      rows.swapAt(place, place + offset)
      store(entry, rows)
      return true
   }

   /// Sets the draw's layout: its outcomes, nil for as many as the chances need, and where the share of no item lies.
   /// Says whether something changed.
   @discardableResult
   public static func set_roll(_ project: BattleProject, out_of: Int?, empty given: String? = nil) throws -> Bool
   {
      let now = roll(project)
      let empty = given.map(Json.string) ?? now.empty

      guard let place = empty.text, EMPTY_PLACES.contains(place) else
      {
         throw DocumentError("empty: one of \(BattleChecks.listed(EMPTY_PLACES)), got \(JsonText.repr(empty))")
      }

      let outcomes = out_of.map(Json.int) ?? .null

      guard now.out_of != outcomes || now.empty != empty else
      {
         return false
      }

      try project.guarded {
         let section = JsonObject()
         section.set(OUT_OF_KEY, out_of.map(Json.int))
         section.set(EMPTY_KEY, place == EMPTY_PLACES[0] ? .none : .some(empty))
         project.data_of(ROLL_KEY).set(ROLL_KEY, section.count == 0 ? .none : .some(.object(section)))
      }

      return true
   }
}
