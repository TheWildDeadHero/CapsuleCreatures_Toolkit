@testable import TurquoiseCore

/// Affine animations, effects on the screen's lines and the engine's scenes.
enum MotionCalls
{
   // -- affine animations --------------------------------------------------------------------------------------------

   /// Makes the steps of a request in a file of affine animations.
   static func affine(_ request: JsonObject) throws -> Json
   {
      let numbers = try AffineNumbers(request.text("engine") ?? "")
      let file = try Document.open(request.text("path") ?? "", schema: AffineAnimations.SCHEMA)
      return AssetEditCalls.steps(request, file, shown: [{ try shown($0, $1, file, numbers) }],
                                  edits: [{ try edit($0, $1, file.data, numbers) }])
   }

   private static func shown(_ name: String, _ step: JsonObject, _ file: Document,
                             _ numbers: AffineNumbers) throws -> Json?
   {
      switch name
      {
         case "affine sample":
            return .string(JsonText.format(.object(AffineAnimations.sample(numbers))))

         case "affine problems":
            return .strings(AffineAnimations.problems(file.data, numbers))

         case "affine run":
            return try run(AffineAnimations.commands(file.data, step.integer("index") ?? 0), step, numbers)

         case "affine export":
            return .bool(try AffineExport.write(file, named: step["named"].is_truthy, to: step.text("to") ?? "",
                                                numbers))

         default:
            return nil
      }
   }

   private static func run(_ commands: [Json], _ step: JsonObject, _ numbers: AffineNumbers) throws -> Json
   {
      let shape = step.text("shape").flatMap(AffinePicture.Shape.init) ?? .ball

      return .array(JsonArray(try AffineRun.steps(commands, count: step.integer("count") ?? 0, numbers).map { state in
         let matrix = state.matrix
         let picture = state.number.isMultiple(of: step.integer("every") ?? 1)
            ? AssetEditCalls.digest(AffinePicture.draw(matrix, shape, is_double: step["double"].is_truthy)) : .null
         return [.integers([state.number, state.command, state.frames_left, state.repeats, state.x_scale, state.y_scale,
                            state.rotation, matrix.pa, matrix.pb, matrix.pc, matrix.pd]),
                 .bool(state.has_ended), .string(state.problem), picture]
      }))
   }

   private static func edit(_ name: String, _ step: JsonObject, _ data: JsonObject,
                            _ numbers: AffineNumbers) throws -> Json?
   {
      let (index, row) = (step.integer("index") ?? 0, step.integer("row") ?? 0)
      let kind = step.text("kind").flatMap(AffineCommand.Kind.init) ?? .end
      let text = step.text("name") ?? ""

      switch name
      {
         case "affine add": try AffineAnimations.add(data, text.isEmpty ? AffineAnimations.free_name(data) : text,
                                                     at: index)
         case "affine remove": try AffineAnimations.remove(data, index)
         case "affine rename": try AffineAnimations.rename(data, index, text)
         case "affine insert": try AffineAnimations.add_command(data, index, kind, at: row)
         case "affine drop": try AffineAnimations.remove_command(data, index, row)
         case "affine swap": try AffineAnimations.swap_commands(data, index, row, step.integer("other") ?? 0)
         case "affine kind": try AffineAnimations.set_kind(data, index, row, kind)
         case "affine field":
            try AffineAnimations.set_field(data, index, row, text, step.integer("value") ?? 0, numbers)
         default: return nil
      }

      return .null
   }

   // -- effects on lines ---------------------------------------------------------------------------------------------

   private static let SETTINGS: [(String, WritableKeyPath<ScanlineEffect, Int>)] = [
      ("start_line", \.start_line), ("end_line", \.end_line), ("frequency", \.frequency), ("amplitude", \.amplitude),
      ("delay", \.delay), ("base", \.base), ("period", \.period), ("speed", \.speed), ("radius", \.radius),
      ("growth", \.growth),
   ]

   /// An effect's problems, its tables, what their entries mean and the screen of its last frame.
   static func scanline(_ request: JsonObject) throws -> Json
   {
      let rules = try ScanlineRules(request.text("engine") ?? "")
      var effect = ScanlineEffect(rules)
      effect.register = request.text("register").flatMap(ScanlineEffect.Register.init) ?? .x_scroll
      effect.source = request.text("source").flatMap(ScanlineEffect.Source.init) ?? .wave

      for (name, field) in SETTINGS
      {
         effect[keyPath: field] = request.integer(name) ?? effect[keyPath: field]
      }

      let problems = effect.problems(rules)

      guard problems.isEmpty, case let tables = effect.tables(request.integer("frames") ?? 1, rules),
            let last = tables.last else
      {
         return [.strings(problems)]
      }

      return [.strings(problems), .array(JsonArray(tables.map { AssetCalls.digest($0) })), .integers(last),
              .strings(last.map { effect.meaning($0, rules) }), .integers(last.map(effect.plotted)),
              AssetEditCalls.digest(ScanlinePicture.screen(effect.register, last, rules))]
   }

   // -- scenes -------------------------------------------------------------------------------------------------------

   /// The scenes, where the viewer may be, and frames a viewer draws.
   static func scenes(_ request: JsonObject) throws -> Json
   {
      let engine = request.text("engine") ?? ""

      if let path = request.text("viewer")
      {
         let viewer = try SceneViewer(path)

         if request.has("check")
         {
            let found = try viewer.check()
            return [.bool(found.is_right), .string(found.report)]
         }

         return .array(JsonArray(try (request.array("frames")?.integers ?? []).map {
            AssetEditCalls.digest(try viewer.frame($0))
         }))
      }

      let scenes = SceneList.read(engine).map { scene -> Json in
         [.int(scene.index), .string(scene.name), .int(scene.frames.lowerBound), .int(scene.frames.count)]
      }

      return [.array(JsonArray(scenes)), .strings(SceneViewer.candidates(engine, variable: request.text("variable"))),
              .optional(SceneViewer.find(engine))]
   }
}
