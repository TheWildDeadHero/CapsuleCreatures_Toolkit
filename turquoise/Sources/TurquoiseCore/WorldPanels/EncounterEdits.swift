import Foundation

/// Changes of a world's wild encounters: how creatures are met, each map's encounter tables and the tables maps share.
/// The ones that take a document's data are called inside its `edit`; the ones that take the world make their own steps.
enum EncounterEdits
{
   /// What tables name besides species.
   enum Named: String
   {
      case method, condition, shared

      var what: String { self == .shared ? "shared table" : rawValue }
   }

   static let NEW_RATE: Json = "1/10"
   static let SLOTS = 0...EncounterCompiler.MAX_SLOTS - 1

   private static let METHODS = "encounter_methods"
   private static let CONDITIONS = "encounter_conditions"
   private static let SHARED = "encounter_tables"
   private static let BATTLE = "battle"
   private static let ENCOUNTERS = "encounters"
   private static let TABLES = "tables"
   private static let ENTRIES = "entries"
   private static let EDITOR = "editor"
   private static let LABEL = "label"

   private static let FOLDER = "encounters"
   private static let SHARED_FILE = "encounters/shared.json"
   private static let MAX_LEVEL = 255
   private static let PERCENT = 100.0

   /// The highest level told while the world names no battle data.
   private static let LEVEL_MAX = 100

   /// The species a slot's description lists.
   private static let SPECIES_SHOWN = 4

   // -- the world's settings -----------------------------------------------------------------------------------------

   private static var default_methods: JsonArray
   {
      return JsonArray([.object(JsonObject([("name", .string(EncounterCompiler.STEP)),
                                            ("trigger", .string(EncounterCompiler.STEP))]))])
   }

   /// How creatures are met; a world that doesn't say has steps.
   static func methods(_ world: JsonObject) -> [JsonObject] { (world.array(METHODS) ?? default_methods).objects }

   static func method_names(_ world: JsonObject) -> [String] { methods(world).map { $0["name"].words } }

   static func trigger(_ method: JsonObject) -> String
   {
      return method.get("trigger", missing: .string(EncounterCompiler.STEP)).words
   }

   /// The methods a step on an encounter cell rolls.
   private static func step_methods(_ world: JsonObject) -> Set<String>
   {
      return Set(methods(world).filter { trigger($0) == EncounterCompiler.STEP }.map { $0["name"].words })
   }

   static func conditions(_ world: JsonObject) -> [String] { world.texts(CONDITIONS) }

   private static func check_name(_ name: String, _ taken: [String], _ needs: String, _ what: String) throws
   {
      guard !name.is_blank else
      {
         throw DocumentError(needs)
      }

      guard !taken.contains(name) else
      {
         throw DocumentError("there is a \(what) \(JsonText.repr(name)) already")
      }
   }

   static func add_method(_ world: JsonObject, _ name: String, trigger: String) throws
   {
      let listed = world.array(METHODS) ?? default_methods
      try check_name(name, method_names(world), "a method needs a name", "method")

      guard listed.count < EncounterCompiler.MAX_METHODS else
      {
         throw DocumentError("a world has up to \(EncounterCompiler.MAX_METHODS) methods")
      }

      let method = JsonObject([("name", .string(name))])
      try set(world, method, trigger, nil)
      listed.append(.object(method))
      world[METHODS] = .array(listed)
   }

   /// Changes what rolls a method, and the movement modes it works for; nil: all of them.
   static func set_method(_ world: JsonObject, _ name: String, trigger: String, vehicles: [String]?) throws
   {
      let listed = world.array(METHODS) ?? default_methods

      guard let method = listed.objects.first(where: { $0.text("name") == name }) else
      {
         throw DocumentError("no method \(JsonText.repr(name))")
      }

      try set(world, method, trigger, vehicles)
      world[METHODS] = .array(listed)
   }

   private static func set(_ world: JsonObject, _ method: JsonObject, _ trigger: String, _ vehicles: [String]?) throws
   {
      guard EncounterCompiler.TRIGGERS.contains(trigger) else
      {
         throw DocumentError("a method's trigger is \(EncounterCompiler.TRIGGERS.joined(separator: " or "))")
      }

      method["trigger"] = .string(trigger)
      method.remove("vehicles")

      guard let vehicles else
      {
         return
      }

      guard trigger == EncounterCompiler.STEP else
      {
         throw DocumentError("vehicles apply to step methods only")
      }

      let known = WorldRules.vehicle_names(world)

      if let unknown = vehicles.first(where: { !known.contains($0) })
      {
         throw DocumentError("no vehicle class \(JsonText.repr(unknown)) (the world's: \(known.joined(separator: ", ")))")
      }

      method["vehicles"] = .strings(vehicles)
   }

   static func add_condition(_ world: JsonObject, _ name: String) throws
   {
      try check_name(name, conditions(world), "a condition needs a name", "condition")
      let listed = world.array_or_new(CONDITIONS)

      guard listed.count < EncounterCompiler.MAX_CONDITIONS else
      {
         throw DocumentError("a world has up to \(EncounterCompiler.MAX_CONDITIONS) conditions (one bit each)")
      }

      listed.append(.string(name))
   }

   static func battle_file(_ world: JsonObject) -> String? { world.text(BATTLE) }

   /// Names the battle data the species come from, relative to the world.
   static func set_battle(_ world: JsonObject, _ relative: String) { world[BATTLE] = .string(relative) }

   /// The species encounters may name, and the highest level.
   static func species(_ world: World) throws -> (names: [String], level_max: Int)
   {
      guard let file = battle_file(world.file.data) else
      {
         return ([], LEVEL_MAX)
      }

      let found = try Species(battle: world.resolve(file), world.open_battle()?.sources() ?? ManifestSources())
      return (found.names, found.level_max)
   }

   // -- files --------------------------------------------------------------------------------------------------------

   /// A map's encounter file, or nil when it has none.
   static func file(_ world: World, of map: String) throws -> Document?
   {
      let map = try world.map(map)
      return try map.data.text(ENCOUNTERS).map { try world.encounter_file(Files.join(Files.folder(of: map.path), $0)) }
   }

   /// A map's encounter file; a map without one gets it.
   static func file_or_new(_ world: World, of name: String) throws -> Document
   {
      if let found = try file(world, of: name)
      {
         return found
      }

      let map = try world.map(name)
      var path = world.resolve("\(FOLDER)/\(name).json")
      var number = 1

      // A file that an undo left open, empty and unwritten, is used again.
      while world.is_taken(path) && !world.is_unused(path)
      {
         path = world.resolve("\(FOLDER)/\(name)_\(number).json")
         number += 1
      }

      try map.edit("Add encounters")
      {
         map.data[ENCOUNTERS] = .string(Files.relative(path, to: Files.folder(of: map.path)))
      }

      return try world.encounter_file(path)
   }

   /// The file of the tables maps share, or nil when there is none.
   static func shared_file(_ world: World) throws -> Document?
   {
      return try world.file.data.text(SHARED).map { try world.encounter_file(world.resolve($0)) }
   }

   /// The file of the shared tables; a world without one gets it.
   static func shared_file_or_new(_ world: World) throws -> Document
   {
      if world.file.data.text(SHARED) == nil
      {
         try world.file.edit("Add shared encounter tables") { world.file.data[SHARED] = .string(SHARED_FILE) }
      }

      return try world.encounter_file(world.resolve(world.file.data.text(SHARED) ?? SHARED_FILE))
   }

   /// Every encounter file with the map it belongs to; the shared one has none.
   private static func files(_ world: World) throws -> [(map: String?, file: Document)]
   {
      let own = try world.map_names.compactMap { name in try file(world, of: name).map { (map: name as String?, file: $0) } }
      return own + (try shared_file(world).map { [(map: nil, file: $0)] } ?? [])
   }

   // -- tables -------------------------------------------------------------------------------------------------------

   static func tables(_ file: JsonObject?) -> [JsonObject] { file?.objects(TABLES) ?? [] }

   private static func table(_ file: JsonObject, _ index: Int) throws -> JsonObject
   {
      let tables = tables(file)

      guard tables.indices.contains(index) else
      {
         throw DocumentError("no table \(index)")
      }

      return tables[index]
   }

   /// Odds, checked as the engine does.
   private static func checked(rate: Json) throws -> Json
   {
      if let problem = Compiled({ try EncounterCompiler.rate(rate, "rate") }).error
      {
         throw DocumentError(problem.replacingOccurrences(of: "rate: ", with: ""))
      }

      return rate
   }

   /// Odds as they are shown: "1/10 (10%)".
   static func describe(rate: Json) -> String
   {
      guard !rate.is_null else
      {
         return "-"
      }

      guard let odds = Compiled({ try EncounterCompiler.rate(rate, "rate") }).value else
      {
         return "\(JsonText.repr(rate)) (invalid)"
      }

      return "\(odds.n)/\(odds.m) (\(String(format: "%.3g", PERCENT * Double(odds.n) / Double(odds.m)))%)"
   }

   /// Odds as they are typed.
   static func text(rate: Json) -> String
   {
      let parts = rate.array?.items.map(\.words) ?? []
      return rate.is_null ? "" : parts.count == 2 ? parts.joined(separator: "/") : rate.words
   }

   /// A table's label, which only the editors show.
   static func label(_ table: JsonObject) -> String { table.child(EDITOR)?.text(LABEL) ?? "" }

   private static func check_slot(_ file: JsonObject, _ slot: Json, _ method: Json, except: JsonObject? = nil) throws
   {
      guard let number = slot.integer, SLOTS.contains(number) else
      {
         throw DocumentError("slots are 0-\(SLOTS.upperBound)")
      }

      guard !tables(file).contains(where: { $0 !== except && $0["slot"] == slot && $0["method"] == method }) else
      {
         throw DocumentError("slot \(number) has a \(JsonText.repr(method)) table already")
      }
   }

   /// Adds a table to a map's file.
   /// - Parameter shared: the shared table it rolls, or nil: its own entries.
   /// - Returns: its place in the file.
   @discardableResult
   static func add_table(_ file: JsonObject, slot: Int, method: String, rate: Json = NEW_RATE, label: String = "",
                         shared: String? = nil) throws -> Int
   {
      try check_slot(file, .int(slot), .string(method))
      let table = JsonObject([("slot", .int(slot)), ("method", .string(method))])

      if !label.isEmpty
      {
         table[EDITOR] = .object(JsonObject([(LABEL, .string(label))]))
      }

      if let shared
      {
         table["table"] = .string(shared)

         if !rate.is_null
         {
            table["rate"] = try checked(rate: rate)
         }
      }
      else
      {
         table["rate"] = try checked(rate: rate)
         table[ENTRIES] = []
      }

      let list = file.array_or_new(TABLES)
      list.append(.object(table))
      return list.count - 1
   }

   /// Adds a table to the shared file.
   @discardableResult
   static func add_shared(_ file: JsonObject, _ name: String, rate: Json = NEW_RATE) throws -> Int
   {
      try check_name(name, tables(file).compactMap { $0.text("name") }, "a shared table needs a name", "shared table")
      let list = file.array_or_new(TABLES)
      list.append(.object(JsonObject([("name", .string(name)), ("rate", try checked(rate: rate)), (ENTRIES, [])])))
      return list.count - 1
   }

   static func remove_table(_ file: JsonObject, _ index: Int) throws
   {
      _ = try table(file, index)
      file.array(TABLES)?.items.remove(at: index)
   }

   /// Changes a map's table. What is nil stays; null odds are the shared table's.
   static func set_table(_ file: JsonObject, _ index: Int, slot: Int? = nil, method: String? = nil, rate: Json? = nil,
                         label: String? = nil) throws
   {
      let table = try table(file, index)
      let (new_slot, new_method) = (slot.map(Json.int) ?? table["slot"], method.map(Json.string) ?? table["method"])
      try check_slot(file, new_slot, new_method, except: table)

      if slot != nil
      {
         table["slot"] = new_slot
      }

      if method != nil
      {
         table["method"] = new_method
      }

      if let rate, rate.is_null
      {
         guard table.has("table") else
         {
            throw DocumentError("a table with its own entries needs a rate")
         }

         table.remove("rate")
      }
      else if let rate
      {
         table["rate"] = try checked(rate: rate)
      }

      if let label
      {
         set_label(table, label)
      }
   }

   private static func set_label(_ table: JsonObject, _ label: String)
   {
      if !label.isEmpty
      {
         table.child_or_new(EDITOR)[LABEL] = .string(label)
      }
      else if let editor = table.child(EDITOR)
      {
         editor.remove(LABEL)

         if editor.count == 0
         {
            table.remove(EDITOR)
         }
      }
   }

   static func set_shared_rate(_ file: JsonObject, _ index: Int, _ rate: Json) throws
   {
      try table(file, index)["rate"] = try checked(rate: rate)
   }

   /// Makes a map's table roll a shared one; its own entries and odds go.
   static func link(_ file: JsonObject, _ index: Int, _ name: String) throws
   {
      let table = try table(file, index)
      table.remove(ENTRIES)
      table.remove("rate")
      table["table"] = .string(name)
   }

   /// Copies the shared table a map's table rolls into it.
   static func unlink(_ world: World, _ file: JsonObject, _ index: Int) throws
   {
      let table = try table(file, index)

      guard let shared = try table.text("table").flatMap({ try find_shared(world, $0) }) else
      {
         throw DocumentError("no shared table \(JsonText.repr(table["table"]))")
      }

      table.remove("table")

      if !table.has("rate")
      {
         table["rate"] = shared.get("rate", missing: NEW_RATE).copy()
      }

      table[ENTRIES] = shared.get(ENTRIES, missing: []).copy()
   }

   private static func find_shared(_ world: World, _ name: String) throws -> JsonObject?
   {
      return tables(try shared_file(world)?.data).first { $0.text("name") == name }
   }

   /// The odds and entries a table rolls with.
   static func resolved(_ world: World, _ table: JsonObject) -> (rate: Json, entries: [JsonObject])
   {
      guard table.has("table") else
      {
         return (table["rate"], table.objects(ENTRIES))
      }

      let shared = table.text("table").flatMap { try? find_shared(world, $0) }
      return (table.get("rate", missing: shared?["rate"] ?? .null), shared?.objects(ENTRIES) ?? [])
   }

   // -- entries ------------------------------------------------------------------------------------------------------

   private static func entries(_ file: JsonObject, _ index: Int) throws -> JsonArray
   {
      let table = try table(file, index)

      guard !table.has("table") else
      {
         throw DocumentError("this table uses the shared table \(JsonText.repr(table["table"])): edit that one, or copy " +
                             "it here first")
      }

      return table.array_or_new(ENTRIES)
   }

   private static func entry(_ list: JsonArray, _ index: Int) throws -> JsonObject
   {
      guard list.items.indices.contains(index), let entry = list.items[index].object else
      {
         throw DocumentError("no entry \(index)")
      }

      return entry
   }

   /// Levels as they are stored: one, or the lowest and the highest.
   private static func checked(levels: Json) throws -> Json
   {
      let ends = levels.integer.map { [$0, $0] } ?? levels.array?.integers

      guard let ends, ends.count == 2, levels.array.map({ $0.count == 2 }) != false else
      {
         let is_pair = levels.array?.count == 2
         throw DocumentError(is_pair ? "levels are 1-\(MAX_LEVEL), lowest first" : "levels are a level or [lowest, highest]")
      }

      guard 1 <= ends[0], ends[0] <= ends[1], ends[1] <= MAX_LEVEL else
      {
         throw DocumentError("levels are 1-\(MAX_LEVEL), lowest first")
      }

      return ends[0] == ends[1] ? .int(ends[0]) : .integers(ends)
   }

   private static func check(modifiers: JsonArray) throws
   {
      guard modifiers.count <= EncounterCompiler.MAX_MODIFIERS else
      {
         throw DocumentError("an entry has up to \(EncounterCompiler.MAX_MODIFIERS) modifiers")
      }

      for modifier in modifiers.items
      {
         guard let given = modifier.object, given.count == 2, given.has("when"), given.has("multiply") else
         {
            throw DocumentError("a modifier is {\"when\": condition, \"multiply\": number}")
         }

         let place = "multiplier for \(given["when"].words)"

         if let problem = Compiled({ try EncounterCompiler.multiplier(given["multiply"], place) }).error
         {
            throw DocumentError(problem)
         }
      }
   }

   /// Adds an entry.
   /// - Returns: its place in the table.
   @discardableResult
   static func add_entry(_ file: JsonObject, _ index: Int, species: String, levels: Json, weight: Json = 1,
                         _ fields: JsonObject = JsonObject()) throws -> Int
   {
      let list = try entries(file, index)

      guard list.count < EncounterCompiler.MAX_ENTRIES else
      {
         throw DocumentError("a table has up to \(EncounterCompiler.MAX_ENTRIES) entries")
      }

      list.append(.object(JsonObject([("species", .string(species)), ("levels", try checked(levels: levels)),
                                      ("weight", 1)])))
      let given = fields.shallow_copy()
      given["weight"] = weight
      try set_entry(file, index, list.count - 1, given)
      return list.count - 1
   }

   /// Changes fields of an entry: species, levels, weight, requires, excludes and modifiers. An empty list goes.
   static func set_entry(_ file: JsonObject, _ index: Int, _ number: Int, _ fields: JsonObject) throws
   {
      let entry = try entry(try entries(file, index), number)

      guard !fields.has("species") || fields.text("species")?.is_blank == false else
      {
         throw DocumentError("an entry needs a species")
      }

      let levels: Json = fields.has("levels") ? try checked(levels: fields["levels"]) : .null

      guard !fields.has("weight") || fields.integer("weight").map((1...EncounterCompiler.MAX_WEIGHT).contains) == true else
      {
         throw DocumentError("weights are 1-\(EncounterCompiler.MAX_WEIGHT)")
      }

      try fields.array("modifiers").map(check(modifiers:))
      let wanted = { (key: String) in Set((fields.has(key) ? fields : entry).texts(key)) }

      guard wanted("requires").isDisjoint(with: wanted("excludes")) else
      {
         throw DocumentError("a condition cannot be both required and excluded")
      }

      for (key, value) in [("species", fields["species"]), ("levels", levels), ("weight", fields["weight"])]
         where !value.is_null
      {
         entry[key] = value
      }

      for key in ["requires", "excludes", "modifiers"] where fields.has(key)
      {
         if fields.array(key)?.count ?? 0 > 0
         {
            entry[key] = fields[key].copy()
         }
         else
         {
            entry.remove(key)
         }
      }
   }

   static func remove_entry(_ file: JsonObject, _ index: Int, _ number: Int) throws
   {
      let list = try entries(file, index)
      _ = try entry(list, number)
      list.items.remove(at: number)
   }

   /// Moves an entry up or down; at the end of the list it stays.
   /// - Returns: its new place.
   @discardableResult
   static func move_entry(_ file: JsonObject, _ index: Int, _ number: Int, by delta: Int) throws -> Int
   {
      let list = try entries(file, index)

      guard list.items.indices.contains(number), list.items.indices.contains(number + delta) else
      {
         return number
      }

      list.items.swapAt(number, number + delta)
      return number + delta
   }

   /// Levels as they are typed: "5" or "3-5".
   static func text(levels: Json) -> String
   {
      let ends = levels.array?.items.map(\.words) ?? []
      return ends.count == 2 ? ends.joined(separator: "-") : levels.words
   }

   static func levels(from text: String) throws -> Json
   {
      let parts = text.filter { $0 != " " }.split(separator: "-", maxSplits: 1, omittingEmptySubsequences: false)
      let numbers = parts.compactMap { Int($0) }

      guard numbers.count == parts.count else
      {
         throw DocumentError("levels look like 5 or 3-5, got \(JsonText.repr(text))")
      }

      return numbers.count == 1 ? .int(numbers[0]) : .integers(numbers)
   }

   /// Modifiers as they are typed: "rain x0, night x2.5".
   static func text(modifiers: Json) -> String
   {
      return (modifiers.array?.objects ?? []).map { "\($0["when"].words) x\($0["multiply"].words)" }.joined(separator: ", ")
   }

   static func modifiers(from text: String) throws -> Json
   {
      let mark = " x"

      let found = try text.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
                          .map { part -> Json in
         let given = part.replacingOccurrences(of: "*", with: mark)

         guard let split = given.range(of: mark, options: .backwards) else
         {
            throw DocumentError("modifiers look like 'rain x0, night x2', got \(JsonText.repr(part))")
         }

         // What isn't a number ("1/2", "50%") is read by the compiler.
         let factor = given[split.upperBound...].trimmingCharacters(in: .whitespaces)
         let value = Int(factor).map(Json.int) ?? Double(factor).map(Json.double) ?? .string(factor)
         let when = given[..<split.lowerBound].trimmingCharacters(in: .whitespaces)
         return .object(JsonObject([("when", .string(when)), ("multiply", value)]))
      }

      return .array(JsonArray(found))
   }

   // -- names --------------------------------------------------------------------------------------------------------

   private static func names(_ world: World, _ kind: Named) throws -> [String]
   {
      switch kind
      {
         case .method: return method_names(world.file.data)
         case .condition: return conditions(world.file.data)
         case .shared: return tables(try shared_file(world)?.data).compactMap { $0.text("name") }
      }
   }

   /// Whether a table uses a name.
   private static func uses(_ table: JsonObject, _ kind: Named, _ name: String) -> Bool
   {
      switch kind
      {
         case .method:
            return table.text("method") == name

         case .shared:
            return table.text("table") == name

         case .condition:
            return table.objects(ENTRIES).contains { entry in
               (entry.texts("requires") + entry.texts("excludes")).contains(name) ||
                  entry.objects("modifiers").contains { $0.text("when") == name }
            }
      }
   }

   private static func rename(_ kind: Named, _ old: String, to new: String, in table: JsonObject)
   {
      switch kind
      {
         case .method:
            table["method"] = .string(new)

         case .shared:
            table["table"] = .string(new)

         case .condition:
            for entry in table.objects(ENTRIES)
            {
               for key in ["requires", "excludes"] where entry.texts(key).contains(old)
               {
                  entry[key] = .strings(entry.texts(key).map { $0 == old ? new : $0 })
               }

               entry.objects("modifiers").filter { $0.text("when") == old }.forEach { $0["when"] = .string(new) }
            }
      }
   }

   /// Renames a method, condition or shared table, in every table that uses it too, in one undo step.
   static func rename(_ world: World, _ kind: Named, _ old: String, to new: String) throws
   {
      guard !new.is_blank else
      {
         throw DocumentError("names cannot be empty")
      }

      guard old != new else
      {
         return
      }

      let names = try names(world, kind)

      guard names.contains(old) else
      {
         throw DocumentError("no \(kind.rawValue) \(JsonText.repr(old))")
      }

      guard !names.contains(new) else
      {
         throw DocumentError("there is a \(kind.rawValue) \(JsonText.repr(new)) already")
      }

      let label = "Rename \(kind.what)"

      try EditGroup.run(label)
      {
         let owner = try kind == .shared ? shared_file(world) ?? world.file : world.file

         try owner.edit(label)
         {
            switch kind
            {
               case .method:
                  let listed = world.file.data.array(METHODS) ?? default_methods
                  listed.objects.first { $0.text("name") == old }?["name"] = .string(new)
                  world.file.data[METHODS] = .array(listed)

               case .condition:
                  let listed = world.file.data.array(CONDITIONS)
                  listed.map { list in list.items = list.items.map { $0.text == old ? .string(new) : $0 } }

               case .shared:
                  tables(owner.data).first { $0.text("name") == old }?["name"] = .string(new)
            }
         }

         for (_, file) in try files(world) where tables(file.data).contains(where: { uses($0, kind, old) })
         {
            try file.edit(label)
            {
               tables(file.data).filter { uses($0, kind, old) }.forEach { rename(kind, old, to: new, in: $0) }
            }
         }
      }
   }

   /// Removes a method, condition or shared table that nothing uses.
   static func remove(_ world: World, _ kind: Named, _ name: String) throws
   {
      let users = try files(world).filter { tables($0.file.data).contains { uses($0, kind, name) } }

      guard users.isEmpty else
      {
         let listed = users.map { $0.map.map { "map \($0)" } ?? "shared tables" }.joined(separator: ", ")
         throw DocumentError("the \(kind.rawValue) \(JsonText.repr(name)) is used by \(listed)")
      }

      let names = try names(world, kind)

      guard names.contains(name) else
      {
         throw DocumentError("no \(kind.what) \(JsonText.repr(name))")
      }

      guard kind != .method || names.count > 1 else
      {
         throw DocumentError("a world keeps at least one method")
      }

      let owner = try kind == .shared ? shared_file(world) ?? world.file : world.file

      try owner.edit("Remove \(kind.what)")
      {
         switch kind
         {
            case .method: owner.data.array(METHODS)?.items.removeAll { $0.object?.text("name") == name }
            case .condition: owner.data.array(CONDITIONS)?.items.removeAll { $0.text == name }
            case .shared: owner.data.array(TABLES)?.items.removeAll { $0.object?.text("name") == name }
         }
      }
   }

   // -- what tables give ---------------------------------------------------------------------------------------------

   /// An entry's weight while some conditions hold, as the engine computes it: 0 when they keep it out.
   private static func weight(_ entry: JsonObject, _ active: Set<String>) -> Int
   {
      guard active.isSuperset(of: entry.texts("requires")), active.isDisjoint(with: entry.texts("excludes")) else
      {
         return 0
      }

      var weight = entry.integer("weight") ?? 0

      for modifier in entry.objects("modifiers") where modifier.text("when").map(active.contains) == true
      {
         guard let factor = Compiled({ try EncounterCompiler.multiplier(modifier["multiply"], "multiply") }).value else
         {
            return 0
         }

         weight = weight * factor >> EncounterCompiler.FIXED_SHIFT
      }

      return weight
   }

   /// How often each entry comes up while some conditions hold, 0 to 1.
   static func shares(_ entries: [JsonObject], _ active: Set<String>) -> [Double]
   {
      let weights = entries.map { weight($0, active) }
      let total = weights.reduce(0, +)
      return weights.map { total == 0 ? 0 : Double($0) / Double(total) }
   }

   /// The slot of an encounter cell, or nil when it is none.
   static func slot(of attributes: Int?) -> Int?
   {
      return attributes.flatMap { AttributeCell.get($0, .encounter) != 0 ? AttributeCell.get($0, .slot) : nil }
   }

   /// A map's encounter cells by slot, in the order the map stores them.
   static func cells(_ map: JsonObject) -> [Int: [Cell]]
   {
      var found: [Int: [Cell]] = [:]

      for chunk in map.objects("chunks")
      {
         guard let at = chunk.array("at")?.integers, at.count == 2 else
         {
            continue
         }

         for (y, row) in (chunk.array("cells")?.arrays ?? []).enumerated()
         {
            for (x, value) in row.items.enumerated()
            {
               if let slot = slot(of: value.integer)
               {
                  found[slot, default: []].append(Cell(at[0] * MapFormat.CHUNK + x, at[1] * MapFormat.CHUNK + y))
               }
            }
         }
      }

      return found
   }

   /// The slots a step on a map rolls something in.
   static func rolling_slots(_ world: World, _ map: String) -> Set<Int>
   {
      let steps = step_methods(world.file.data)
      let tables = tables((try? file(world, of: map))?.data)
      return Set(tables.filter { steps.contains($0["method"].words) }.compactMap { $0.integer("slot") })
   }

   /// A slot's tables with their odds and species.
   static func describe(_ world: World, _ map: String, slot: Int) -> String
   {
      let tables = tables((try? file(world, of: map))?.data).filter { $0.integer("slot") == slot }

      guard !tables.isEmpty else
      {
         return "slot \(slot): no encounter table"
      }

      return "slot \(slot): " + tables.map { table in
         let (rate, entries) = resolved(world, table)
         let species = entries.map { $0["species"].words }.distinct()
         let shown = species.prefix(SPECIES_SHOWN).joined(separator: ", ") + (species.count > SPECIES_SHOWN ? ", ..." : "")
         let shared = table.has("table") ? "shared \(table["table"].words)" : ""
         let title = label(table).isEmpty ? shared : label(table)
         let odds = describe(rate: rate).prefix { $0 != " " }
         return "\(table["method"].words)\(title.isEmpty ? "" : " " + JsonText.repr(title)) \(odds): " +
                (species.isEmpty ? "no entries" : shown)
      }.joined(separator: "; ")
   }

   // -- problems -----------------------------------------------------------------------------------------------------

   /// What the engine's encounter compiler refuses, or nil.
   /// - Parameter map: the only map whose tables are checked, or nil: all.
   static func error(_ world: World, map: String?) -> String?
   {
      return Compiled { () throws -> EncounterCompiler.Encounters in
         var documents = world.open_battle()?.sources().documents ?? [:]
         var maps: [(name: String, path: String)] = []

         for (_, file) in try files(world)
         {
            documents[file.path] = .object(file.data)
         }

         // Of a map, the compiler reads the name of its file only; the levels of the worlds tree may give it.
         for name in world.map_names
         {
            let map = try world.map(name)
            let read = (try? world.resolved_map(name)) ?? map.data
            documents[map.path] = .object(JsonObject([(ENCOUNTERS, read[ENCOUNTERS])]))
            maps.append((name, map.path))
         }

         let data = Manifests.strip(world.file.data)
         return try EncounterCompiler.compile(data, world_path: world.file.path, classes: WorldRules.vehicle_names(data),
                                              maps: maps, only: map.map { [$0] }, ManifestSources(documents))
      }.error
   }

   /// What is odd about a map's tables, besides what the compiler refuses.
   static func problems(_ world: World, map name: String) -> [String]
   {
      guard let map = try? world.map(name).data else
      {
         return []
      }

      let steps = step_methods(world.file.data)
      let cells = cells(map)
      let rolling = rolling_slots(world, name)

      var found = cells.keys.sorted().filter { !rolling.contains($0) }.map { slot -> String in
         let here = cells[slot] ?? []
         return "warning: map \(name): \(here.count) encounter cell(s) in slot \(slot), which has no step table (nothing " +
                "rolls there)" + (here.first.map { " (\($0.x), \($0.y))" } ?? "")
      }

      // Tables without a slot go last; the ones of a slot stay in their order.
      let tables = tables((try? file(world, of: name))?.data)
      let slots = tables.map { $0.integer("slot") }.distinct().sorted { ($0 ?? .max) < ($1 ?? .max) }

      for table in slots.flatMap({ slot in tables.filter { $0.integer("slot") == slot } })
      {
         let (method, slot) = (table["method"].words, table["slot"].words)
         let entries = resolved(world, table).entries
         let shared = table.text("table")

         if steps.contains(method), table.integer("slot").flatMap({ cells[$0] }) == nil
         {
            found.append("info: map \(name): the \(method) table of slot \(slot) has no encounter cells")
         }

         if let shared, (try? find_shared(world, shared)) == nil
         {
            found.append("error: map \(name): slot \(slot) uses shared table \(JsonText.repr(shared)), which does not exist")
         }
         else if entries.isEmpty
         {
            found.append("warning: map \(name): the \(method) table of slot \(slot) has no entries (it never starts an " +
                         "encounter)")
         }
         else if entries.allSatisfy({ $0["requires"].is_truthy })
         {
            found.append("info: map \(name): every entry of the \(method) table of slot \(slot) needs a condition (no " +
                         "encounter without one)")
         }
      }

      return found
   }

   /// The shared tables no map uses.
   static func shared_problems(_ world: World) -> [String]
   {
      let used = Set(world.map_names.flatMap { name in
         tables((try? file(world, of: name))?.data).compactMap { $0.text("table") }
      })

      return tables((try? shared_file(world))?.data).filter { $0.text("name").map(used.contains) != true }.map {
         "info: shared table \(JsonText.repr($0["name"])) is used by no map"
      }
   }
}
