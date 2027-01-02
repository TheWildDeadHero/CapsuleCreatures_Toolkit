@testable import TurquoiseCore

/// Animation script banks with their runs, and lists of machine extensions.
enum MachineCalls
{
   // -- animation scripts --------------------------------------------------------------------------------------------

   private static func lifetime(_ value: Json) -> AnimationLifetime
   {
      let parts = value.array?.items ?? []
      return AnimationLifetime(frames: parts[0].integer ?? 1, argument: parts[1].integer, offset: parts[2].integer ?? 0)
   }

   private static func operand(_ operand: AnimationBank.Operand) -> Json
   {
      switch operand
      {
         case .number(let value): return .int(value)
         case .list(let values): return .integers(values)
      }
   }

   /// A bank's contents, and a run for each of the asked settings.
   static func bank(_ request: JsonObject) throws -> Json
   {
      let bank = try AnimationBank.open(request.text("path") ?? "")
      let commands: Json

      do
      {
         commands = .array(JsonArray(try bank.commands().map { command in
            [.int(command.address), .string(command.name), .string(bank.operand_words(command)), .int(command.size),
             .array(JsonArray(command.operands.map(operand))), .string(AnimationStepper.lane(command).rawValue)]
         }))
      }
      catch
      {
         commands = ["error": .string(words(for: error))]
      }

      return [.bool(bank.is_indexed),
              .array(JsonArray(bank.scripts.map { [.string($0.name), .int($0.address)] })),
              .array(JsonArray(bank.symbols.map { [.int($0.kind), .int($0.index), .string($0.name)] })),
              .array(JsonArray(bank.operations.sorted { $0.key < $1.key }.map {
                 [.int($0.key), .string($0.value.name), .string($0.value.signature)]
              })),
              commands, .strings(bank.problems()), .array(JsonArray(request.objects("runs").map { run(bank, $0) }))]
   }

   private static func run(_ bank: AnimationBank, _ request: JsonObject) -> Json
   {
      var settings = AnimationStepper.Settings()
      settings.default_lifetime = AnimationLifetime(frames: request.integer("life") ?? 1)
      settings.sound_frames = request.integer("sound") ?? 0
      settings.limit = request.integer("limit") ?? 1

      for (name, value) in request.child("lives")?.entries ?? JsonObject().entries
      {
         settings.lifetimes[name] = lifetime(value)
      }

      let stepper = AnimationStepper(bank, script: request.integer("script") ?? 0, settings)

      let states = stepper.states.map { state -> Json in
         [.int(state.frame), .int(state.next), .bool(state.is_waiting), .int(state.frames_to_wait),
          .bool(state.is_active), .integers(state.arguments), .integers(state.calls), .int(state.visuals),
          .int(state.sound_tasks), .integers(state.ran), .string(state.error)]
      }

      let events = stepper.events.map { event -> Json in
         [.int(event.frame), .string(event.lane.rawValue), .int(event.address), .string(event.name),
          .string(event.operands), .string(event.note)]
      }

      let visuals = stepper.visuals.map { visual -> Json in
         [.string(visual.lane.rawValue), .string(visual.name), .int(visual.made), .optional(visual.finished),
          .int(visual.address)]
      }

      let alive = stepper.alive(at: stepper.states.count / 2).map(\.name)
      return [.array(JsonArray(states)), .array(JsonArray(events)), .array(JsonArray(visuals)), .strings(alive)]
   }

   // -- extensions ---------------------------------------------------------------------------------------------------

   /// Everything a list of extensions shows.
   static func extensions(_ request: JsonObject) throws -> Json
   {
      let list = try ExtensionList(.init(manifests: request.texts("manifests"), usage: request.texts("usage"),
                                         sizes: request.text("sizes")))

      let rows = list.rows.map { row -> Json in
         let operation = row.operation
         return [.string(row.table), .int(operation.id), .string(operation.name), .string(row.kind.rawValue),
                 .string(row.manifest.name), .string(operation.owner), .int(operation.tier), .bool(operation.waits),
                 .optional(operation.size), .string(operation.symbol), .string(operation.reason),
                 .strings(row.operands), .strings(row.steps), .string(operation.parity), .strings(operation.glitches),
                 .optional(row.uses), .optional(row.bytes), row.is_implemented.map(Json.bool) ?? .null,
                 .string(row.milestone), .optional(row.owner_bytes)]
      }

      let progress = list.progress.map { table -> Json in
         [.string(table.table), .int(table.rows.count), .int(table.count(.generic)), .int(table.count(.alias)),
          .int(table.alias_percent), .int(table.count(.native)), .int(table.proven), .optional(table.unused)]
      }

      let found = list.rows(nil, [.native, .alias], containing: request.text("text") ?? "").map(\.operation.name)
      return [.array(JsonArray(rows)), .strings(list.errors), .strings(list.warnings), .array(JsonArray(progress)),
              .string(list.report), .strings(found)]
   }

   /// The files of a game's script machine found in folders.
   static func game(_ request: JsonObject) -> Json
   {
      let found = ExtensionList.game(request.text("engine") ?? "", in: request.texts("folders"))
      return found.map { [.strings($0.manifests), .strings($0.usage)] } ?? .null
   }
}
