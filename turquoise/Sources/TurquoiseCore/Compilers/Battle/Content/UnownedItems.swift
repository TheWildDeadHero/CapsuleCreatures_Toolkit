/// The items creatures met without an owner hold (the engine's tools/battlec/unowned_items.py).
public struct UnownedItems
{
   public static let MAX_UNOWNED_ITEMS = 4
   public static let UNOWNED_ITEMS_KEY = "unowned_items"
   public static let ROLL_KEY = "unowned_item_roll"

   /// Where the draw's empty share lies.
   public static let EMPTY_PLACES = ["last", "first"]
   public static let MAX_OUT_OF = BattleChecks.U16_MAX

   private static let ITEM_KEYS: Set = ["item", "chance"]
   private static let ROLL_KEYS: Set = ["out_of", "empty"]

   /// An item and its chance in lowest terms.
   struct Chance
   {
      /// The item's number, from 1 on.
      let item: Int
      let numerator: Int
      let denominator: Int
   }

   /// An item and its outcomes of the draw.
   public struct Share: Equatable
   {
      public let item: Int
      public let share: Int
   }

   /// The draw's outcomes.
   public let out_of: Int
   public let empty_first: Bool

   /// The items of every species that lists some.
   public let by_species: OrderedMap<String, [Share]>

   static func greatest_divisor(_ a: Int, _ b: Int) -> Int { b == 0 ? a : greatest_divisor(b, a % b) }

   private static func list(_ value: Json, _ items: [String], _ where_: String) throws -> [Chance]
   {
      guard let entries = value.array, entries.count <= MAX_UNOWNED_ITEMS else
      {
         throw ManifestError("\(where_): a list of up to \(MAX_UNOWNED_ITEMS) {\"item\", \"chance\"} entries")
      }

      var found: [Chance] = []

      for (index, value) in entries.items.enumerated()
      {
         let place = "\(where_)[\(index)]"
         let entry = try BattleChecks.keys(value, ITEM_KEYS, place)
         let shown = JsonText.repr(entry["item"])

         guard let item = entry.text("item").flatMap(items.firstIndex) else
         {
            throw ManifestError("\(place).item: an item of the manifest, got \(shown)")
         }

         guard !found.contains(where: { $0.item == item + 1 }) else
         {
            throw ManifestError("\(place).item: \(shown) is listed twice (give it once, with the chances added)")
         }

         let odds = try BattleChecks.odds(entry["chance"], "\(place).chance")

         guard odds.n > 0 else
         {
            throw ManifestError("\(place).chance: above 0 (leave the item out instead)")
         }

         let divisor = greatest_divisor(odds.n, odds.d)
         found.append(Chance(item: item + 1, numerator: odds.n / divisor, denominator: odds.d / divisor))
      }

      return found
   }

   /// Whether chances add up to at most 1. Up to four 16-bit denominators fit a common one of 64 bits.
   private static func fit(_ chances: [Chance]) -> Bool
   {
      let common = chances.reduce(UInt64(1)) { $0 * UInt64($1.denominator) }
      var left = common

      for chance in chances
      {
         let part = common / UInt64(chance.denominator) * UInt64(chance.numerator)

         guard part <= left else
         {
            return false
         }

         left -= part
      }

      return true
   }

   /// Reads every species' list.
   private static func lists(_ battle: JsonObject, _ items: [String],
                             _ where_: String) throws -> OrderedMap<String, [Chance]>
   {
      var found: OrderedMap<String, [Chance]> = OrderedMap()

      for (index, value) in (battle.array("species")?.items ?? []).enumerated()
      {
         guard let species = value.object, !species[UNOWNED_ITEMS_KEY].is_null else
         {
            continue
         }

         let place = "\(where_): species[\(index)] (\(species["name"].words)).\(UNOWNED_ITEMS_KEY)"
         let chances = try list(species[UNOWNED_ITEMS_KEY], items, place)

         guard fit(chances) else
         {
            throw ManifestError("\(place): the chances add up to more than 1")
         }

         if !chances.isEmpty
         {
            found[species.text("name") ?? ""] = chances
         }
      }

      return found
   }

   /// Reads the draw's layout.
   private static func roll(_ value: Json, _ chances: [Chance], _ where_: String) throws -> (Int, Bool)
   {
      let place = "\(where_): \(ROLL_KEY)"
      let given = try BattleChecks.keys(value.is_null ? .object(JsonObject()) : value, ROLL_KEYS, place)
      let empty = given.get("empty", missing: .string(EMPTY_PLACES[0]))

      guard let empty_place = empty.text.flatMap(EMPTY_PLACES.firstIndex) else
      {
         throw ManifestError("\(place).empty: one of \(BattleChecks.listed(EMPTY_PLACES)), got \(JsonText.repr(empty))")
      }

      guard !given["out_of"].is_null else
      {
         return (try least_draw(chances, place), empty_place == 1)
      }

      guard let out_of = given.integer("out_of"), (1...MAX_OUT_OF).contains(out_of) else
      {
         throw ManifestError("\(place).out_of: an integer 1-\(MAX_OUT_OF), got \(JsonText.repr(given["out_of"]))")
      }

      if let chance = chances.first(where: { out_of % $0.denominator != 0 })
      {
         let shown = chance.denominator == 1 ? "\(chance.numerator)" : "\(chance.numerator)/\(chance.denominator)"
         throw ManifestError("\(place).out_of: a chance of \(shown) is not a whole share of \(out_of)")
      }

      return (out_of, empty_place == 1)
   }

   /// The smallest draw every chance is a whole share of.
   private static func least_draw(_ chances: [Chance], _ where_: String) throws -> Int
   {
      let denominators = chances.map(\.denominator).distinct()
      let factors = factors(denominators)

      // The number itself is only shown when it is too large, and may then be longer than 64 bits.
      let digits = factors.reduce([1]) { multiplied($0, by: $1) }
      let shown = digits.reversed().map(String.init).joined()

      guard let found = Int(shown), found <= MAX_OUT_OF else
      {
         throw ManifestError("\(where_): the chances need a draw of \(shown) outcomes (above \(MAX_OUT_OF)); give " +
                             "\"out_of\" with a value every chance divides")
      }

      return found
   }

   /// Factors whose product is the least common multiple of some numbers.
   private static func factors(_ numbers: [Int]) -> [Int]
   {
      var powers: [Int: Int] = [:]

      for number in numbers
      {
         var (rest, divisor) = (number, BattleChecks.PAIR)

         while rest > 1
         {
            guard divisor * divisor <= rest else
            {
               divisor = rest
               powers[divisor] = max(powers[divisor] ?? 1, divisor)
               break
            }

            var power = 1

            while rest % divisor == 0
            {
               (rest, power) = (rest / divisor, power * divisor)
            }

            powers[divisor] = max(powers[divisor] ?? 1, power)
            divisor += 1
         }
      }

      return Array(powers.values)
   }

   private static let DECIMAL = 10

   /// Multiplies a number given as decimal digits, lowest first.
   private static func multiplied(_ digits: [Int], by factor: Int) -> [Int]
   {
      var carry = 0
      var found = digits.map { digit in
         let value = digit * factor + carry
         carry = value / DECIMAL
         return value % DECIMAL
      }

      while carry > 0
      {
         found.append(carry % DECIMAL)
         carry /= DECIMAL
      }

      return found
   }

   /// Reads the lists of a battle, or nil when no species has one.
   public static func table(_ battle: JsonObject, _ where_: String = "battle",
                            structure_where: String = "structure") throws -> UnownedItems?
   {
      let items = battle.objects("items").map { $0.text("name") ?? "" }
      let lists = try lists(battle, items, where_)
      let (out_of, empty_first) = try roll(battle[ROLL_KEY], lists.values.flatMap { $0 }, structure_where)

      guard !lists.is_empty else
      {
         return nil
      }

      let shares = lists.entries.map { name, chances in
         (name, chances.map { Share(item: $0.item, share: out_of / $0.denominator * $0.numerator) })
      }

      return UnownedItems(out_of: out_of, empty_first: empty_first, by_species: OrderedMap(shares))
   }

   /// Checks that every listed item can be held.
   func check_holdable(_ names: [String], _ fields: [BattleInventory.ItemFields], _ where_: String) throws
   {
      for (species, shares) in by_species.entries
      {
         if let share = shares.first(where: { !fields[$0.item - 1].holdable })
         {
            throw ManifestError("\(where_): species \(JsonText.repr(species)) \(UnownedItems.UNOWNED_ITEMS_KEY): " +
                                "\(JsonText.repr(names[share.item - 1])) is not holdable")
         }
      }
   }
}
