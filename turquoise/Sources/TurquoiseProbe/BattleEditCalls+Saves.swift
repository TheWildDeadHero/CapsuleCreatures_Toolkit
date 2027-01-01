@testable import TurquoiseCore

/// Test saves and the save files made of them.
extension BattleEditCalls
{
   private static let IMAGE_FILE = "out.sav"

   private static func image_path(_ project: BattleProject) -> String
   {
      return Files.join(Files.folder(of: project.battle.path), IMAGE_FILE)
   }

   private typealias SaveCall = (TestSave, BattleArguments) throws -> Any?

   private static func reads(_ run: @escaping SaveCall) -> BattleEdit
   {
      return { try run(TestSave.open($0, $1.text("save")), $1) }
   }

   private static func changes(_ run: @escaping SaveCall) -> BattleEdit
   {
      return { project, given in
         let save = try TestSave.open(project, given.text("save"))
         return try save.change("change") { try run(save, given) }
      }
   }

   private static func hex(_ bytes: [UInt8]) -> String
   {
      return bytes.map { $0 < 16 ? "0" + String($0, radix: 16) : String($0, radix: 16) }.joined()
   }

   private static func row(_ creature: TestSave.Creature) -> [Json]
   {
      return [.int(creature.slot), .string(creature.species), .int(creature.level)]
   }

   static let SAVES: [String: BattleEdit] = [
      "save.bag": reads { save, _ in save.bag },
      "save.put": changes { try $0.put($1.text("item"), $1.number("count")) },
      "save.take": changes { try $0.take($1.text("item"), $1.maybe_number("count")) },
      "save.check": reads { save, _ in try save.problems() },
      "save.create": { project, given in _ = try TestSave.create(project, given.text("name")); return nil },
      "save.paths": { project, _ in TestSave.paths(project).map(Files.name) },
      "save.boxed": reads { save, _ in save.boxed.map(row) },
      "save.max_level": reads { save, _ in save.max_level() },
      "save.put_creature": changes {
         try $0.put_creature($1.text("species"), level: $1.number("level"), slot: $1.maybe_number("slot"))
      },
      "save.remove_creature": changes { try $0.remove_creature(slot: $1.number("slot")); return nil },
      "save.set_boxed_egg": changes {
         try $0.set_boxed_egg(slot: $1.number("slot"), hatch: $1.maybe_number("hatch"))
         return nil
      },
      "save.set_current_box": changes { try $0.set_current_box($1.number("box")); return nil },
      "save.counters": reads { save, _ in
         try save.counters().map { [Json.string($0.name), .int($0.counted), .int($0.every)] }
      },
      "save.set_counter": changes { try $0.set_counter($1.text("name"), $1.number("steps")); return nil },
      "save.held": reads { $0.held(in: $1.maybe_text("nursery")).map { row($0.creature) + [.int($0.gained)] } },
      "save.result": reads {
         $0.result(in: $1.maybe_text("nursery")).map { row($0).dropFirst() + [Json.optional($0.hatch)] }
      },
      "save.put_held": changes {
         try $0.put_held(slot: $1.number("slot"), $1.text("species"), level: $1.number("level"),
                         gained: $1.number("gained"), in: $1.maybe_text("nursery"))
         return nil
      },
      "save.take_held": changes {
         try $0.take_held(slot: $1.number("slot"), in: $1.maybe_text("nursery"))
         return nil
      },
      "save.set_result": changes { save, given in
         let nursery = given.maybe_text("nursery")

         if let species = given.maybe_text("species")
         {
            try save.set_result(species, hatch: given.maybe_number("hatch"), level: given.number("level"), in: nursery)
         }
         else
         {
            save.clear_result(in: nursery)
         }

         return nil
      },
      "save.game_block": reads { save, _ in
         try save.game_block().map { block -> Json in
            ["version": .int(block.version), "size": .int(block.size),
             "rows": .array(JsonArray(block.rows.map { .string($0.bytes) }))]
         }
      },
      "save.game_block_summary": reads { save, _ in save.game_block_summary },
      "save.set_game_block": changes {
         try $0.set_game_block(version: $1.number("version"), size: $1.number("size"), hex: $1.text("hex"))
         return nil
      },
      "save.clear_game_block": changes { save, _ in save.clear_game_block(); return nil },
      "save.read_game_block": changes { save, _ in try save.read_game_block(from: image_path(save.project)) },
      "save.image": reads { save, given in
         try save.export(to: image_path(save.project), for: given.maybe_text("platform"))
         return hex(try save.image(for: given.maybe_text("platform")))
      },
      "save.report": { project, given in
         let report = try SaveReport(project, for: given.maybe_text("platform"))
         return [Json.string(report.text), .bool(report.is_over)]
      },
      "save.history": { project, _ in try SaveHistory(project)?.lines },
      "scripts.names": { project, _ in
         let names: ScriptBattle

         do
         {
            names = try ScriptBattle(project.battle.path)
         }
         catch let error as ScriptError
         {
            throw DocumentError(error.reason)
         }

         let made = ValueDump.json(names).object!
         made["incoming"] = .array(JsonArray(names.calls.methods.map { .bool($0.is_incoming) }))
         return Json.object(made)
      },
      "scripts.check": { project, _ in
         guard let manifest = project.scripts_manifest() else
         {
            return nil
         }

         let scripts = try ScriptProject.open(manifest)
         let surroundings = try ScriptSurroundings(scripts.manifest, at: manifest,
                                                   engine: EngineFolder.find(for: manifest))
         return surroundings.check(scripts.manifest, scripts.texts).diagnostics.map {
            [Json.bool($0.is_error), .string($0.reason), .int($0.line)]
         }
      },
      "save.record_shapes": { project, _ in try SaveHistory(project)?.record() },
   ]
}
