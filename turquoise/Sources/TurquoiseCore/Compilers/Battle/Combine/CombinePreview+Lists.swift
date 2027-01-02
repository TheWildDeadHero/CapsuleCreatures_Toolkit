/// The moves and list entries a combination's result may choose from.
extension CombinePreview
{
   /// An entry of a list and how much of it carries over.
   public struct Entry: Equatable
   {
      public let value: Int
      public let name: String
      public let amount: Int
   }

   /// What a list offers a result.
   public struct Offer
   {
      public let role: String
      public let limit: Int
      public let chooser: String
      public let entries: [Entry]
   }

   private func species(_ name: String) -> Int { values.battle.species.firstIndex { $0.name == name }! }

   /// The inputs that are creatures.
   private func creatures(_ given: [JsonObject]) -> [JsonObject]
   {
      return zip(given, method.records).filter { $1 != nil }.map(\.0)
   }

   // -- moves --------------------------------------------------------------------------------------------------------

   private func known_moves(_ given: JsonObject) throws -> [Int]
   {
      return try (given.array("moves")?.items ?? []).map { value in
         guard let name = value.text else
         {
            return value.whole ?? 0
         }

         guard let move = values.battle.names["moves"].firstIndex(of: name) else
         {
            throw DocumentError("no move \(JsonText.repr(name))")
         }

         return move
      }
   }

   private func moves(from source: CombineMoves.Source, _ species: Int, _ known: [[Int]]) -> [Int]
   {
      let entry = values.battle.species[species]
      let learnt = entry.learnset.map(\.move)
      let own = values.combine.combine_moves[species]
      let is_known = { (move: Int) in known.contains { $0.contains(move) } }

      if source.from != nil
      {
         // One input's moves in the order of its slots, those the source's list has.
         let one = known.indices.contains(source.from_slot) ? known[source.from_slot] : []
         let lists = ["combine_moves": own, "shared_level_up": learnt, "teachable_known": entry.teachable ?? []]
         return one.filter { lists[source.kind]?.contains($0) ?? true }
      }

      switch source.kind
      {
         case "known":
            return known.flatMap { $0 }

         case "combine_moves":
            return own.filter { source.all || is_known($0) }

         case "shared_level_up":
            return learnt.filter { move in known.allSatisfy { $0.contains(move) } }

         default:
            return (entry.teachable ?? []).filter(is_known)
      }
   }

   /// The moves the method's sources gather for a result, before the chooser picks.
   func moves(for result: String, _ given: [JsonObject]) throws -> [String]
   {
      let known = try creatures(given).map(known_moves)
      var found: [Int] = []

      for source in method.moves.sources where source.on
      {
         var taken = 0

         for move in moves(from: source, species(result), known)
            where !found.contains(move) && found.count < CombineMoves.MAX_CANDIDATES
         {
            guard source.limit == 0 || taken < source.limit else
            {
               break
            }

            found.append(move)
            taken += 1
         }
      }

      return found.map { values.battle.names["moves"][$0] }
   }

   // -- lists --------------------------------------------------------------------------------------------------------

   /// A role's elements of a record.
   private func elements(_ given: JsonObject, _ role: String, _ count: Int) -> [Int]
   {
      let found = given.child(role).map { by_stat in values.battle.stats.map { by_stat[$0.name].whole ?? 0 } } ??
                  given.array(role)?.items.map { $0.whole ?? 0 } ?? []
      return Array((found + Array(repeating: 0, count: count)).prefix(count))
   }

   private func name(_ list: CombineList, _ value: Int) -> String
   {
      let number = list.is_by_place ? value + 1 : value
      let names: [String]

      switch list.name_kind
      {
         case CombineList.OWN_NAMES:
            names = list.names

         case CombineList.LIST_NAMES[0]:
            names = []

         case "species":
            names = values.battle.species.map(\.name)

         default:
            names = values.battle.names[list.name_kind]
      }

      return names.indices.contains(number - 1) ? names[number - 1] : "\(number)"
   }

   /// How much of an entry a record's elements have.
   private static func amount(_ value: Int, _ list: CombineList, _ entries: [Int], _ amounts: [Int]) -> Int
   {
      return list.is_by_place ? entries[value] : zip(entries, amounts).filter { $0.0 == value }.map(\.1).max() ?? 0
   }

   private func offer(_ list: CombineList, _ given: [JsonObject], _ inputs: [String: Int]) throws -> Offer
   {
      let ones = Array(repeating: 1, count: list.count)

      let read = given.enumerated().filter { list.from == nil || $0.offset == list.from_slot }.map { _, record in
         (elements(record, list.role, list.count),
          list.amounts.map { elements(record, $0, list.count) } ?? ones)
      }

      // A new record has its roles' own values; what the effect code writes is not known here.
      let own = { (role: String) in
         let value = values.battle.layout.custom.first { $0.name == role }?.default ?? 0
         return Array(repeating: value, count: list.count)
      }
      let result = (own(list.role), list.amounts.map(own) ?? ones)

      var seen: Set<Int> = []
      var entries: [Entry] = []

      for value in read.flatMap({ list.is_by_place ? Array(0..<list.count) : $0.0 })
         where (value != 0 || list.is_by_place) && entries.count < CombineMoves.MAX_CANDIDATES
      {
         guard seen.insert(value).inserted else
         {
            continue
         }

         let amounts = read.map { CombinePreview.amount(value, list, $0.0, $0.1) }
         let parts = [value, amounts.max() ?? 0, amounts.reduce(0, +), amounts.count { $0 > 0 },
                      CombinePreview.amount(value, list, result.0, result.1)]
         let names = CombineScope.ENTRY_PARTS.map { "\(CombineScope.ENTRY).\($0)" }
         let amount = list.amount == CombineExpressions.NO_EXPR
            ? parts[1] : try values.value(list.amount, inputs.merging(zip(names, parts)) { $1 })

         if amount >= (list.is_by_place ? 0 : 1)
         {
            entries.append(Entry(value: value, name: name(list, value), amount: min(amount, list.top)))
         }
      }

      return Offer(role: list.role, limit: list.limit, chooser: list.chooser, entries: entries)
   }

   /// What each of the method's lists offers a result.
   func offers(for result: String, _ given: [JsonObject]) throws -> [Offer]
   {
      let species = species(result)
      var inputs = try values.inputs(method, given)
      let level = try level(of: species, inputs)
      inputs.merge(values.species(species, under: CombineScope.RESULT)) { $1 }
      inputs["\(CombineScope.RESULT).level"] = level
      return try method.lists.map { try offer($0, creatures(given), inputs) }
   }
}
