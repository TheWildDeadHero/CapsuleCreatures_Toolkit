/// The sections of the engine's save files that hold what a battle's rules describe (the engine's
/// tools/save_layout.py).
struct SaveSections
{
   private static let NURSERY = "nursery"

   /// The version of the section with several nurseries.
   private static let SEVERAL_NURSERIES = 2

   private static let SHORT = MemoryLayout<UInt16>.size
   private static let LONG = MemoryLayout<UInt32>.size

   private static let (BAG_HEAD, POCKET_HEAD, BAG_ENTRY) = (1, 2, 6)
   private static let (PARTY_HEAD, BOXES_HEAD) = (7, 10)
   private static let (SCRIPT_HEAD, BANK_HEAD) = (1, 7)
   private static let (NURSERY_HEAD, NURSERIES_HEAD, NURSERIES_ENTRY, STAY_HEAD) = (9, 7, 7, 5)
   private static let (CONTACTS_HEAD, CONTACT_LIST, CONTACT_HEAD) = (7, 5, 12)
   private static let (IMAGE_HEAD, IMAGE_ENTRY) = (32, 12)

   private let battle: CompiledBattle

   /// How the game's saves hold its flags and variables; none without scripts.
   private let banks: [SaveShapes.Bank]

   init(_ battle: CompiledBattle, _ banks: [SaveShapes.Bank])
   {
      self.battle = battle
      self.banks = banks
   }

   // -- the most bytes -----------------------------------------------------------------------------------------------

   var boxes_bytes: Int
   {
      guard let storage = battle.storage, storage.slots > 0 else
      {
         return 0
      }

      return SaveSections.BOXES_HEAD + storage.used_bytes + storage.slots * battle.layout.box_bytes
   }

   var script_bytes: Int
   {
      let used = banks.compactMap(\.bytes.integer).filter { $0 > 0 }
      return used.isEmpty ? 0 : SaveSections.SCRIPT_HEAD + used.reduce(0) { $0 + SaveSections.BANK_HEAD + $1 }
   }

   private var nursery_bytes: Int
   {
      let (nurseries, record) = (battle.combine.nurseries, battle.layout.bytes)

      guard !nurseries.isEmpty else
      {
         return 0
      }

      let head = nurseries.count == 1 ? SaveSections.NURSERY_HEAD
                 : SaveSections.NURSERIES_HEAD + nurseries.count * SaveSections.NURSERIES_ENTRY
      return nurseries.reduce(head) { $0 + $1.slots * (SaveSections.STAY_HEAD + record) + record }
   }

   private var contacts_bytes: Int
   {
      return battle.calls.map { calls in
         SaveSections.CONTACTS_HEAD + calls.lists.count * SaveSections.CONTACT_LIST +
            calls.contacts * (SaveSections.CONTACT_HEAD + battle.layout.bytes)
      } ?? 0
   }

   /// The most bytes a save takes.
   var image_bytes: Int
   {
      let (inventory, layout) = (battle.inventory, battle.layout)
      let bag = SaveSections.BAG_HEAD + inventory.pockets.count * SaveSections.POCKET_HEAD +
                inventory.slot_count * SaveSections.BAG_ENTRY
      let party = SaveSections.PARTY_HEAD + layout.party_size * layout.bytes
      let sections = [bag, party, boxes_bytes, script_bytes, nursery_bytes, contacts_bytes]
      return sections.filter { $0 > 0 }.reduce(SaveSections.IMAGE_HEAD) { $0 + SaveSections.IMAGE_ENTRY + $1 }
   }

   // -- a save -------------------------------------------------------------------------------------------------------

   /// A save file with some contents.
   func image(_ contents: SaveContents) throws -> [UInt8]
   {
      let several = battle.combine.nurseries.count > 1
      let sections = ["bag": bag(contents), "party": record_head + [0], "boxes": boxes(contents),
                      "script": try script(contents.variables), SaveSections.NURSERY: nurseries(contents),
                      "contacts": contacts]
      return SaveImage(sequence: 1, sections: sections,
                       versions: several ? [SaveSections.NURSERY: SaveSections.SEVERAL_NURSERIES] : [:]).bytes
   }

   private func short(_ value: Int) -> [UInt8] { SaveImage.little(value, bytes: SaveSections.SHORT) }
   private func long(_ value: Int) -> [UInt8] { SaveImage.little(value, bytes: SaveSections.LONG) }

   /// The number of the game's record layout, and a record's bytes.
   private var record_head: [UInt8] { record_head(battle.layout.bytes) }
   private func record_head(_ size: Int) -> [UInt8] { long(battle.layout.record_hash) + short(size) }

   /// A pocket's slots in the order the engine keeps them.
   private func ordered(_ slots: [(item: Int, count: Int)],
                        _ pocket: BattleInventory.Pocket) -> [(item: Int, count: Int)]
   {
      guard pocket.close_up else
      {
         return slots
      }

      switch pocket.sort
      {
         case "index":
            return slots.sorted { $0.item < $1.item }
         case "name":
            return slots.sorted { first, second in
               let (name, other) = (battle.items[first.item].name, battle.items[second.item].name)
               return name == other ? first.item < second.item : name.lexicographicallyPrecedes(other)
            }
         default:
            return slots
      }
   }

   private func bag(_ contents: SaveContents) -> [UInt8]
   {
      let pockets = battle.inventory.pockets

      return pockets.enumerated().reduce(into: [UInt8(pockets.count)]) { bytes, pocket in
         let slots = ordered(contents.bag[pocket.offset] ?? [], pocket.element)
         bytes += short(slots.count)
         slots.forEach { bytes += long(battle.inventory.items[$0.item].save_key) + short($0.count) }
      }
   }

   private func boxes(_ contents: SaveContents) -> [UInt8]
   {
      guard let storage = battle.storage, storage.slots > 0 else
      {
         return []
      }

      let size = battle.layout.box_bytes
      let slots = contents.boxes.keys.sorted()
      var used = [UInt8](repeating: 0, count: storage.used_bytes)
      slots.forEach { used[$0 / UInt8.bitWidth] |= 1 << ($0 % UInt8.bitWidth) }

      let head = record_head(size) + [UInt8(storage.box_count)] + short(storage.box_size)
      return head + [UInt8(contents.current_box)] + used + slots.flatMap { contents.boxes[$0]!.prefix(size) }
   }

   private func nurseries(_ contents: SaveContents) -> [UInt8]
   {
      let nurseries = battle.combine.nurseries
      let is_named = nurseries.count > 1
      var (heads, body): ([UInt8], [UInt8]) = ([], [])

      guard !nurseries.isEmpty else
      {
         return []
      }

      for (index, nursery) in nurseries.enumerated()
      {
         let own = contents.nurseries[index] ?? .init()
         let stays = own.slots.sorted { $0.key < $1.key }
         let used = stays.reduce(0) { $0 | 1 << $1.key }
         stays.forEach { body += [UInt8($0.value.level)] + long($0.value.gained) + $0.value.record }
         body += own.result ?? []
         heads += (is_named ? long(nursery.key) : []) + [UInt8(nursery.slots), UInt8(used), own.result == nil ? 0 : 1]
      }

      return record_head + (is_named ? [UInt8(nurseries.count)] : []) + heads + body
   }

   /// The lists of contacts, all empty.
   private var contacts: [UInt8]
   {
      return battle.calls.map { calls in
         record_head + [UInt8(calls.lists.count)] + calls.lists.flatMap { long($0.key) + [0] }
      } ?? []
   }

   private func script(_ variables: OrderedMap<String, Int>) throws -> [UInt8]
   {
      var left = variables.dictionary
      var parts: [[UInt8]] = []

      for (index, bank) in banks.enumerated()
      {
         let size = bank.bytes.integer ?? 0

         guard size > 0 else
         {
            continue
         }

         var bytes = [UInt8](repeating: 0, count: size)

         for variable in bank.variables
         {
            if let value = left.removeValue(forKey: variable.name)
            {
               let raw = SaveImage.little(min(max(value, variable.range.lowerBound), variable.range.upperBound),
                                          bytes: variable.bytes)
               bytes.replaceSubrange(variable.offset..<(variable.offset + variable.bytes), with: raw)
            }
         }

         parts.append([UInt8(index)] + long(Int(bank.hash)) + short(size) + bytes)
      }

      guard left.isEmpty else
      {
         throw DocumentError("no script variable \(BattleChecks.listed(left.keys.sorted()))")
      }

      return parts.isEmpty ? [] : [UInt8(parts.count)] + parts.flatMap { $0 }
   }
}
