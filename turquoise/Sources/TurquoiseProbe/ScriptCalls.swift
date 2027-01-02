import TurquoiseCore

/// The call that compiles a game's scripts. What comes from the battle and bestiary manifests is part of the request.
enum ScriptCalls
{
   static func compile(_ request: JsonObject, _ language: ScriptLanguage) throws -> Json
   {
      let sources = request.child("sources") ?? JsonObject()
      let page = try CodePage(request.child("page") ?? JsonObject(), "page")
      var inputs = ScriptCompiler.Inputs(page: page) { path in
         guard let text = sources.text(path) else
         {
            throw DocumentError("cannot read \(path): ")
         }

         return text
      }

      if let assets = request.child("assets")
      {
         inputs.assets = Dictionary(uniqueKeysWithValues: assets.entries.map { (UInt32($0) ?? 0, $1.text ?? "") })
      }

      if let path = request.text("world")
      {
         let folder = Files.folder(of: path)
         inputs.world = try ScriptWorld(JsonText.load(path)) { try? .object(JsonText.load(Files.join(folder, $0))) }
      }

      if let given = request.child("battle")
      {
         inputs.battle = { battle(given) }
      }

      if let path = request.child("manifest")?.text("record_layout")
      {
         inputs.record_layout = { try ScriptBattle(record_layout: path) }
      }

      if let given = request.child("bestiary")
      {
         inputs.bestiary = { bestiary(given) }
      }

      let made = ScriptCompiler(request.child("manifest") ?? JsonObject(), language, inputs)
      let diagnostics = made.diagnostics.map {
         [.string($0.is_error ? "error" : "warning"), .string($0.reason), .string($0.file), .int($0.line),
          .int($0.column)] as Json
      }
      let has_errors = made.diagnostics.contains(where: \.is_error)
      return [.array(JsonArray(diagnostics)), has_errors ? .null : made.bank.map { bank($0, made) } ?? .null]
   }

   private static func lists(_ values: [[Int]]) -> Json { .array(JsonArray(values.map(Json.integers))) }

   private static func bank(_ bank: ScriptBank, _ made: ScriptCompiler) -> Json
   {
      let counts = made.operation_counts.filter { $1 > 0 }.sorted { $0.key < $1.key }
      let result: [(String, Json)] =
         [("code", .integers(bank.code.map(Int.init))),
          ("scripts", lists(bank.scripts.map { [$0.offset, $0.length, $0.waits ? 1 : 0] })),
          ("names", .strings(bank.scripts.map(\.name))), ("text", .integers(bank.texts)),
          ("flag_first", .integers(bank.first_flags)), ("flag_bytes", .integers(bank.flag_bytes)),
          ("var_bytes", .integers(bank.variable_bytes)),
          ("vars", lists(bank.variables.map { [$0.lowest, $0.highest, $0.offset, $0.lifetime, $0.bytes] })),
          ("maps", .array(JsonArray(bank.maps.map { [.int(Int($0.key)), .int($0.first_trigger), .int($0.trigger_count),
                                                     .string($0.name)] }))),
          ("triggers", lists(bank.triggers.map { [$0.script, $0.condition, $0.first_dependency, $0.dependency_count,
                                                  $0.kind] })),
          ("deps", .integers(bank.dependencies)), ("flag_names", .strings(bank.flags)),
          ("var_names", .strings(bank.variables.map(\.name))), ("natives", .strings(bank.natives)),
          ("script_count", .int(bank.script_count)), ("uses_self", .strings(bank.self_switch_users.sorted())),
          ("placeholders", lists(bank.placeholders.map { [$0.kind, $0.slot, $0.id, $0.text] })),
          ("name_bytes", .int(bank.name_bytes)), ("field_effects", lists(bank.field_effects)),
          ("step_effects", lists(bank.step_effects)), ("field_actions", lists(bank.field_actions)),
          ("refs", lists(bank.requirements.map { [$0.id, $0.name.kind == .flag ? 0 : 1] })),
          ("flight_points", lists(bank.flight_points)), ("hatch", bank.hatch.map(Json.integers) ?? .null),
          ("calls", bank.calls.map(Json.integers) ?? .null), ("save_bytes", .int(made.save_bytes)),
          ("counts", .array(JsonArray(counts.map { [.string($0.key), .int($0.value)] })))]
      return .object(JsonObject(result))
   }

   private static func battle(_ given: JsonObject) -> ScriptBattle
   {
      var battle = ScriptBattle()
      battle.has_layout = true
      battle.party_size = given.integer("party_size") ?? 0
      battle.roles = given.objects("roles").map {
         ScriptBattle.Role(name: $0.text("name") ?? "", id: $0.integer("id") ?? 0, width: $0.integer("width") ?? 0,
                           count: $0.integer("count") ?? 0)
      }
      battle.items = given.texts("items")
      battle.shops = given.texts("shops")
      battle.field_effects = given.objects("field_effects").map {
         ScriptBattle.FieldEffect(name: $0.text("name") ?? "", label: $0.text("label") ?? "",
                                  expiry: $0.text("expiry"), unit: $0.integer("unit_id") ?? 0,
                                  stacking: $0.integer("stack_id") ?? 0, flags: $0.integer("flags") ?? 0)
      }
      battle.step_effects = given.objects("step_effects").map {
         ScriptBattle.StepEffect(name: $0.text("name") ?? "", label: $0.text("label") ?? "",
                                 every: $0.integer("every") ?? 0, script: $0.text("script"),
                                 damage: $0.integer("damage_id") ?? 0,
                                 messages: $0.array("message_ids")?.integers ?? [])
      }
      battle.field_actions = given.objects("field_actions").map {
         ScriptBattle.FieldAction(name: $0.text("name") ?? "", label: $0.text("label") ?? "",
                                  target: ScriptBattle.FieldAction.Target(rawValue: $0.text("target") ?? "") ?? .none,
                                  target_name: $0.text("target_name") ?? "", script: $0.text("script") ?? "",
                                  question: $0.text("question"), requirement: $0.text("requires") ?? "")
      }
      battle.combine_methods = given.objects("combine_methods").map {
         ScriptBattle.CombineMethod(name: $0.text("name") ?? "",
                                    inputs: ($0.integer("min") ?? 0)...($0.integer("max") ?? 0),
                                    offers_results: $0["offers"].flag == true, takes_from_boxes: $0["from_boxes"].flag == true,
                                    are_items: $0.array("records")?.items.map(\.is_null) ?? [])
      }
      battle.expressions = given.texts("expressions")

      let eggs = given.child("eggs") ?? JsonObject()
      battle.eggs.has_eggs = eggs["eggs"].flag == true
      battle.eggs.nurseries = eggs.texts("nurseries")
      battle.eggs.hatch_script = eggs.text("hatch_script")

      let calls = given.child("calls") ?? JsonObject()
      battle.calls.lists = calls.texts("lists")
      battle.calls.methods = calls.objects("methods").map { ($0.text("name") ?? "", $0["incoming"].flag == true) }
      battle.calls.scripts = Dictionary(uniqueKeysWithValues: (calls.child("scripts") ?? JsonObject()).entries.compactMap {
         name, script in script.text.map { (name, $0) }
      })
      return battle
   }

   private static func bestiary(_ given: JsonObject) -> ScriptBestiary
   {
      let names = { (key: String) in
         (given.child(key) ?? JsonObject()).entries.map { (name: $0, id: $1.integer ?? 0) }
      }
      var bestiary = ScriptBestiary()
      bestiary.entries = names("entries")
      bestiary.parameters = names("params")
      bestiary.functions = names("functions")
      bestiary.areas = names("areas")
      bestiary.dexes = names("dexes")
      bestiary.saved_parameters = given.texts("save_params")
      bestiary.constants = Dictionary(uniqueKeysWithValues: names("ids").map { ($0.name, $0.id) })
      return bestiary
   }
}
