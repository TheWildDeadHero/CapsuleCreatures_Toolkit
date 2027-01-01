/// A test save as the engine's save file, which a desktop build of the game loads.
extension TestSave
{
   private static let SPECIES_ROLE = "species_key"

   /// How the game's saves hold the variables of its scripts; none without scripts.
   static func banks(_ project: BattleProject) throws -> [SaveShapes.Bank]
   {
      guard let manifest = project.scripts_manifest() else
      {
         return []
      }

      do
      {
         return try SaveShapes(manifest, engine: EngineFolder.find(for: manifest)).current
      }
      catch
      {
         throw DocumentError("the game's scripts do not compile: \(words(for: error))")
      }
   }

   /// A creature or an egg as the bytes of a record.
   private static func record(_ battle: CompiledBattle, _ entry: JsonObject) throws -> [UInt8]
   {
      let creature = Creature(entry)

      do
      {
         guard let key = battle.species.first(where: { $0.name == creature.species })?.key else
         {
            throw DocumentError("no such species")
         }

         let values = JsonObject([(SPECIES_ROLE, .int(key)), (LEVEL_KEY, .int(creature.level))])

         if let hatch = creature.hatch
         {
            guard let eggs = battle.combine.eggs else
            {
               throw DocumentError("the structure has no eggs section")
            }

            values[eggs.role_name] = 1
            values[eggs.counter_name] = .int(max(0, min(eggs.counter_max, hatch)))
         }

         return try RecordBytes(RecordTable(battle), values).bytes
      }
      catch
      {
         throw DocumentError("\(creature.species): \(TurquoiseCore.words(for: error))")
      }
   }

   private func bag_contents(_ battle: CompiledBattle) -> [Int: [(item: Int, count: Int)]]
   {
      let slots = bag

      return Dictionary(uniqueKeysWithValues: battle.inventory.pockets.enumerated().map { index, pocket in
         (index, (slots[pocket.name] ?? []).compactMap { slot in
            slot.item.flatMap(battle.names["items"].firstIndex).map { ($0, slot.count ?? 0) }
         })
      })
   }

   private func box_contents(_ battle: CompiledBattle) throws -> [Int: [UInt8]]
   {
      return Dictionary(try boxed_entries.map { entry in
         let slot = entry.integer(TestSave.SLOT_KEY) ?? 0

         do
         {
            return (slot, try TestSave.record(battle, entry))
         }
         catch
         {
            throw DocumentError("boxes: slot \(slot): \(TurquoiseCore.words(for: error))")
         }
      }, uniquingKeysWith: { $1 })
   }

   private func nursery_contents(_ battle: CompiledBattle) throws -> [Int: SaveContents.Nursery]
   {
      var nurseries: [Int: SaveContents.Nursery] = [:]
      let place = { (stated: String?) in
         stated.map { name in battle.combine.nurseries.firstIndex { $0.name == name } ?? 0 } ?? 0
      }

      for entry in held_entries
      {
         let stay = SaveContents.Stay(level: Creature(entry).level, gained: TestSave.gained(entry),
                                      record: try TestSave.record(battle, entry))
         nurseries[place(TestSave.stated_home(entry)), default: .init()].slots[Creature(entry).slot] = stay
      }

      for (stated, entry) in result_entries
      {
         nurseries[place(stated), default: .init()].result = try TestSave.record(battle, entry)
      }

      return nurseries
   }

   /// The bytes of the save file.
   /// - Parameter platform: the console, or nil for the game's first.
   public func image(for platform: String? = nil) throws -> [UInt8]
   {
      let problems = try problems()

      guard problems.isEmpty else
      {
         throw DocumentError("the test save does not check: " + problems.joined(separator: "; "))
      }

      let battle: CompiledBattle

      do
      {
         battle = try project.compiled(for: platform ?? (try? project.targets())?.first)
      }
      catch
      {
         throw DocumentError("the battle data does not compile: \(TurquoiseCore.words(for: error))")
      }

      var contents = SaveContents()
      contents.bag = bag_contents(battle)
      contents.boxes = try box_contents(battle)
      contents.current_box = current_box
      contents.variables = OrderedMap(counted.map { (StepEffectEdits.variable($0.name), $0.steps) })
      let banks = try TestSave.banks(project)

      guard contents.variables.is_empty || !banks.isEmpty else
      {
         throw DocumentError("the test save's step counters need the game's scripts (their implicit variables)")
      }

      contents.nurseries = try nursery_contents(battle)
      return try GameBlock.add(to: SaveSections(battle, banks).image(contents), data)
   }

   /// Writes the save file, and tells its bytes.
   @discardableResult
   public func export(to file: String, for platform: String? = nil) throws -> Int
   {
      let bytes = try image(for: platform)
      try Files.write(file, bytes)
      return bytes.count
   }
}
