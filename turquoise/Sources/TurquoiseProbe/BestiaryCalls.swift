import Foundation
@testable import TurquoiseCore

/// A bestiary's edits, compiled values and views for tests/parity/compare_bestiary.py.
final class BestiaryCalls
{
   private typealias Steps = [[Json]]

   private let engine: String
   private let workspace: [Document]
   private let files: GameManifests
   private var bestiary: Bestiary

   /// Opens a game and makes the "steps" in order: each is an edit's name with its arguments.
   /// - Returns: for every step what it gave or why it was refused, and the state after it.
   static func run(_ request: JsonObject) throws -> Json
   {
      let calls = try BestiaryCalls(request)
      return .array(JsonArray(try (request.array("steps")?.items ?? []).map { step in
         try calls.step(step.array?.items ?? [])
      }))
   }

   /// What scripts may name of the manifest at "path".
   static func names(_ request: JsonObject) throws -> Json
   {
      let found = try BestiaryNames.read(request.text("path") ?? "", ManifestSources())

      func object(_ names: ScriptBestiary.Names) -> Json
      {
         return .object(JsonObject(names.map { ($0.name, .int($0.id)) }))
      }

      let constants = found.constants.sorted { $0.key < $1.key }.map { ($0.key, Json.int($0.value)) }
      return [object(found.entries), object(found.parameters), object(found.functions), object(found.areas),
              object(found.dexes), .strings(found.saved_parameters), .object(JsonObject(constants))]
   }

   /// Every map of the world at "path" at a pixel per cell: its size and its pixels; null: it does not compile.
   static func small_maps(_ request: JsonObject) throws -> Json
   {
      let world = try World.open(request.text("path") ?? "")
      return .object(JsonObject(world.map_names.map { name in
         guard let image = world.compiled_map(name).value.map(MiniMap.draw) else
         {
            return (name, .null)
         }

         return (name, [.int(image.w), .int(image.h), .array(JsonArray(image.rgba.map { .int(Int($0)) }))])
      }))
   }

   private init(_ request: JsonObject) throws
   {
      let folder = request.text("folder") ?? ""
      engine = request.text("engine") ?? ""
      let project = try Document.open(Files.join(folder, "reference/project.json"), schema: GameFile.PROJECT_SCHEMA)
      let path = Files.join(folder, "data/bestiary.json")
      let others = try request.texts("open").map { name in
         let file = Files.join(folder, name)
         return try Document.open(file, schema: try JsonText.load(file).text("schema") ?? "")
      }
      workspace = others
      files = GameManifests { others.filter { $0.dirty } }
      let engine = engine

      if request["create"].flag == true
      {
         bestiary = try BestiaryCreation.create(project, files, is_taken: { _ in false }, engine: { engine })
         return
      }

      bestiary = Bestiary(project: project, file: try Document.open(path, schema: BestiaryFormat.SCHEMA), files: files,
                          engine: { engine })
   }

   private func step(_ step: [Json]) throws -> Json
   {
      let answer: Json

      do
      {
         answer = ["ok": try perform(step.first?.text ?? "", Array(step.dropFirst()))]
      }
      catch
      {
         answer = ["error": .string(words(for: error))]
      }

      return [answer, .string(PlainJson.format(.object(bestiary.data))),
              .strings(bestiary.problems.map { "\($0.is_error ? "error" : "warning"): \($0.text)" })]
   }

   // -- the edits ----------------------------------------------------------------------------------------------------

   private func perform(_ name: String, _ given: [Json]) throws -> Json
   {
      func word(_ i: Int) -> String { given[i].text ?? "" }
      func number(_ i: Int) -> Int { given[i].integer ?? 0 }
      func words(_ i: Int) -> [String] { given[i].array?.texts ?? [] }
      func settings(_ i: Int) -> [(String, Json)] { given[i].object?.entries.map { ($0, $1) } ?? [] }
      func listed(_ i: Int) -> [String]? { given[i].array?.texts }

      switch name
      {
         case "raw":
            let document = workspace.first { $0.path.hasSuffix(word(0)) } ?? bestiary.file
            try document.edit("raw")
            {
               let data = given[1].object?.copy() ?? JsonObject()
               document.data.keys.forEach(document.data.remove)
               data.entries.forEach { document.data[$0] = $1 }
            }

         case "undo": return .bool(bestiary.file.undo())
         case "redo": return .bool(bestiary.file.redo())
         case "save": try bestiary.unsaved.forEach { try $0.save() }
         case "add_entry": return .int(try bestiary.add_entry(word(0), species: given[1].text, at: given[2].integer))
         case "remove_entry": try bestiary.remove_entry(word(0))
         case "move_entry": return .int(try bestiary.move_entry(word(0), by: number(1)))
         case "rename_entry": try bestiary.rename_entry(word(0), to: word(1))
         case "set_species": try bestiary.set_species(word(0), given[1].text)
         case "fill_entries": return .strings(try bestiary.fill_entries())
         case "add_dex": try bestiary.add_dex(word(0), listed(1))
         case "remove_dex": try bestiary.remove_dex(word(0))
         case "rename_dex": try bestiary.rename_dex(word(0), to: word(1))
         case "move_dex": return .int(try bestiary.move_dex(word(0), by: number(1)))
         case "set_dex": try bestiary.set_dex(word(0), listed(1))
         case "dex_add_entry": try bestiary.add_to_dex(word(0), word(1), at: given[2].integer)
         case "dex_remove_entry": try bestiary.remove_from_dex(word(0), word(1))
         case "dex_move_entry": return .int(try bestiary.move_in_dex(word(0), word(1), by: number(2)))
         case "add_param": try bestiary.add_parameter(word(0), word(1), settings(2), at: given[3].integer)
         case "remove_param": return .int(try bestiary.remove_parameter(word(0)))
         case "rename_param": return .int(try bestiary.rename_parameter(word(0), to: word(1)))
         case "move_param": return .int(try bestiary.move_parameter(word(0), by: number(1)))

         case "set_param":
            return .int(try bestiary.set_parameter(word(0), kind: given[1].text, settings(2),
                                                       clears_values: given[3].flag == true))

         case "set_value": try bestiary.set_value(word(0), word(1), given[2])

         case "type_value":
            let value = try BestiaryText.value(bestiary.parameter(word(1)), word(2))
            try bestiary.set_value(word(0), word(1), value)
            return value

         case "shown_value": return .string(try bestiary.shown_value(word(0), word(1)))
         case "add_area": try bestiary.add_area(word(0), words(1))
         case "remove_area": try bestiary.remove_area(word(0))
         case "rename_area": return .int(try bestiary.rename_area(word(0), to: word(1)))
         case "move_area": return .int(try bestiary.move_area(word(0), by: number(1)))
         case "set_area_maps": try bestiary.set_area_maps(word(0), words(1))
         case "set_area_map": try bestiary.set_area_map(word(0), word(1), given[2].flag == true)
         case "add_function": try bestiary.add_function(word(0), kind: word(1))
         case "remove_function": return .int(try bestiary.remove_function(word(0)))
         case "rename_function": return .int(try bestiary.rename_function(word(0), to: word(1)))

         case "set_override":
            let made = try bestiary.set_override(word(0), add: words(1), remove: words(2), clear: words(3),
                                                 is_hidden: given[4].flag)
            return [.strings(made.add), .strings(made.remove), .bool(made.is_hidden)]

         case "add_tier": try bestiary.add_tier(word(0), try BestiaryText.share(word(1)), at: given[2].integer)
         case "remove_tier": try bestiary.remove_tier(word(0))

         case "set_tier":
            try bestiary.set_tier(word(0), to: given[1].text, try given[2].text.map(BestiaryText.share) ?? .null)

         case "move_tier": return .int(try bestiary.move_tier(word(0), by: number(1)))
         case "clear_tiers": return .int(try bestiary.clear_tiers())
         case "add_rule":
            return .int(try bestiary.add_rule(words(0), when: try BestiaryText.condition(word(1)),
                                                  at: given[2].integer))

         case "remove_rule": try bestiary.remove_rule(number(0))

         case "set_rule":
            try bestiary.set_rule(number(0), listed(1), when: try given[2].text.map(BestiaryText.condition) ?? .null)

         case "move_rule": return .int(try bestiary.move_rule(number(0), by: number(1)))
         case "add_task": return .int(try bestiary.add_task(word(0), try task(given, 1), at: given[7].integer))
         case "remove_task": try bestiary.remove_task(word(0))
         case "set_task": try bestiary.set_task(word(0), try task(given, 1))
         case "move_task": return .int(try bestiary.move_task(word(0), by: number(1)))
         case "set_levels": try bestiary.set_levels(try BestiaryText.numbers(word(0), "levels"))
         case "views": return try views(given)
         case "follow": return .strings(try follow(word(0), word(1), word(2)))
         default: throw DocumentError("unknown step \(name)")
      }

      return .null
   }

   /// A task's name, event, counter, steps and points as typed, move and entries, from a place on.
   private func task(_ given: [Json], _ first: Int) throws -> Bestiary.TaskChange
   {
      let values = given.dropFirst(first)
      var made = Bestiary.TaskChange()
      let at = values.startIndex
      made.event = values[at].text
      made.counter = values[at + 1].text
      made.steps = try values[at + 2].text.map { try BestiaryText.numbers($0, "steps") }
      made.points = try values[at + 3].text.map(BestiaryText.points) ?? .null
      made.move = values[at + 4].text
      made.entries = values[at + 5].array?.texts
      made.name = given.count > at + 7 ? given[at + 7].text : nil
      return made
   }

   private func follow(_ kind: String, _ old: String, _ new: String) throws -> [String]
   {
      return try BestiaryFollow.change(bestiary.file, "Rename") { data, file in
         kind == "species" ? BestiaryFollow.species(data, file, old, to: new.isEmpty ? nil : new)
                           : BestiaryFollow.moves(data, file, old, to: new.isEmpty ? nil : new)
      }
   }

   // -- the views ----------------------------------------------------------------------------------------------------

   /// Everything the tabs show: of an entry, with the counters of the previews.
   private func views(_ given: [Json]) throws -> Json
   {
      let counters = given[0].object?.entries.map { ($0, $1.integer ?? 0) } ?? []
      let values = Dictionary(uniqueKeysWithValues: counters)
      var lines = ["maps \(bestiary.map_names) \(bestiary.encounter_maps) \(bestiary.unplaced_maps)",
                   "areas \(bestiary.areas_of_maps.entries.map { "\($0) \($1)" })",
                   "subjects \(bestiary.subjects) counters \(bestiary.counters)",
                   "places \(bestiary.area_places.sorted { $0.key < $1.key }.map { "\($0) \($1)" })"]
      lines.append(attempt { "species \(try bestiary.species_names())" })
      lines += compiled()

      for parameter in bestiary.parameters
      {
         let name = parameter.text("name") ?? ""
         let shown = bestiary.entry_keys.map { key in attempt { try bestiary.shown_value(key, name) } }
         lines.append("shown \(name) \(shown)")
      }

      for state in Bestiary.DexState.allCases
      {
         for entry in [nil, given[1].text]
         {
            lines.append(attempt {
               "\(state) \(try bestiary.reveal(state, values, entry: entry).map { "\($0) \($1)" })"
            })
         }
      }

      for key in bestiary.entry_keys
      {
         lines += [attempt { try habitat(key) },
                   attempt {
                      let rows = try bestiary.habitat_levels(key)
                      return rows.map { "\($0.kind) \($0.name) \($0.lives) \($0.areas)" }.description
                   },
                   attempt { "\(try bestiary.area_tiers(key).entries.map { "\($0) \($1.map(String.init) ?? "-")" })" },
                   attempt { "\(try bestiary.map_tints(key).entries.map { "\($0) \($1.map(String.init) ?? "-")" })" },
                   attempt {
                      let items = try bestiary.held_items(key)
                      return items?.map { "\($0.item) \($0.chance) \($0.share)/\($0.out_of)" }.description ?? "no"
                   },
                   attempt { try research(key, values) }]
      }

      // Swift's descriptions of texts escape single quotes, the other side's don't.
      return .strings(lines.map { $0.replacingOccurrences(of: #"\\+'"#, with: "'", options: .regularExpression) })
   }

   private func attempt(_ text: () throws -> String) -> String
   {
      do
      {
         return try text()
      }
      catch
      {
         return "refused: \(words(for: error))"
      }
   }

   private func habitat(_ key: String) throws -> String
   {
      guard let view = try bestiary.habitat(key) else
      {
         return "\(key) no habitat"
      }

      func text(_ records: [Bestiary.HabitatRecord]) -> [String]
      {
         return records.map {
            "\($0.area) \($0.methods) \($0.conditions) \($0.tiers) \($0.shares.map(BestiaryText.percent))"
         }
      }

      return "\(key) \(text(view.computed)) \(text(view.records)) \(view.added) \(view.removed) \(view.is_hidden)"
   }

   private func research(_ key: String, _ counters: [String: Int]) throws -> String
   {
      guard let view = try bestiary.research(key, counters) else
      {
         return "\(key) no research"
      }

      let tasks = view.tasks.map { "\($0.task) \($0.counter) \($0.value) \($0.reached)/\($0.steps) \($0.points)" }
      return "\(key) \(tasks) \(view.points) \(view.level) \(view.levels)"
   }

   /// What the engine gets.
   private func compiled() -> [String]
   {
      guard let made = bestiary.result.value else
      {
         return ["not compiled"]
      }

      let parameters = made.parameters.map { parameter -> String in
         let words: [Any] = [parameter.name, parameter.kind.rawValue, parameter.is_list, parameter.is_saved,
                             parameter.bytes, parameter.is_signed, parameter.lowest, parameter.highest,
                             parameter.choices, parameter.flags, parameter.most, parameter.key]
         return words.map { "\($0)" }.joined(separator: " ")
      }
      let values = made.values.map { column in
         column.map { value -> String in
            switch value
            {
               case .number(let number): return "\(number)"
               case .codes(let codes), .list(let codes): return "\(codes)"
            }
         }
      }
      let dexes = made.dexes.map { "\($0.name) \($0.entries.map { "\($0)" } ?? "all")" }
      return ["species \(made.species) save \(made.save_bytes) functions \(made.functions.map(\.name))",
              "parameters \(parameters)", "values \(values)", "dexes \(dexes)"]
   }
}
