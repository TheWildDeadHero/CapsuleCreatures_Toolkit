@testable import TurquoiseCore

/// Changes of sprites and direction grids.
enum SpriteCalls
{
   /// A picture after the import step.
   static func picture(_ request: JsonObject) throws -> Json
   {
      var steps = ImageImport()
      steps.fit = request.text("fit").flatMap(ImageImport.Fit.init) ?? .center
      steps.transparency = request.text("transparency").flatMap(ImageImport.Transparency.init) ?? .alpha
      steps.key = Color8(manifest: request["color"]) ?? ImageImport.DEFAULT_KEY
      let image = try PngFile.read(request.text("image") ?? "")
      return AssetEditCalls.digest(steps.prepare(image, request.integer("w") ?? 0, request.integer("h") ?? 0))
   }

   private static func rows(_ places: Range<Int>) -> Json { .integers(places) }

   private static func number(_ step: JsonObject, _ key: String) -> Int { step.integer(key) ?? 0 }

   private static func numbers(_ step: JsonObject, _ key: String) -> [Int] { step.array(key)?.integers ?? [] }

   /// What the panel shows of a sprite, or nil for another question.
   static func shown(_ name: String, _ step: JsonObject, _ project: AssetProject) throws -> Json?
   {
      let key = step.text("key") ?? ""

      switch name
      {
         case "sprite":
            let sprite = try project.get(key)
            let steps = try SpriteEdits.steps(sprite, number(step, "animation"))
            let pairs = steps.map { [$0.frame, $0.duration] as Json }
            return [.int(SpriteEdits.tiles_used(sprite)), .array(JsonArray(pairs)),
                    .array(JsonArray(steps.map(\.flips))),
                    .array(JsonArray(SpriteEdits.timeline(steps).map(\.frame))),
                    SpriteEdits.step_table(sprite).map { .array(JsonArray($0)) } ?? .null]

         case "grid":
            return try shown_grid(project, project.get(key))

         default:
            return nil
      }
   }

   private static func shown_grid(_ project: AssetProject, _ grid: JsonObject) throws -> Json
   {
      var problem: Json = .null
      var drawn: Json = .null

      do
      {
         let cells = try GridEdits.cell_frames(project, grid)
         let colors = cells.colors.map(\.expanded)
         let images = cells.frames.enumerated().map { i, frame in
            i == GridCompiler.MIRRORED_FROM ? frame.painted(colors).mirrored() : frame.painted(colors)
         }
         drawn = .array(JsonArray(images.map { AssetCalls.digest($0.rgba.map(Int.init)) }))
      }
      catch
      {
         problem = .string(words(for: error))
      }

      let walks = GridEdits.animations(grid).indices.map { i in
         Json.array(JsonArray(GridCompiler.DIRECTIONS.map { .optional(GridEdits.compiled_index(grid, i, $0)) }))
      }

      return [.int(GridEdits.columns(grid)), .bool(GridEdits.right_mirrors_left(grid)),
              .strings(GridEdits.rows(grid)), problem, drawn, .array(JsonArray(walks))]
   }

   /// Makes a change; nil when it is none of these.
   static func edit(_ name: String, _ step: JsonObject, _ project: AssetProject) throws -> Json?
   {
      let (key, new) = (step.text("key") ?? "", step.text("new") ?? "")
      let animation = number(step, "animation")
      let (w, h) = (number(step, "w"), number(step, "h"))

      switch name
      {
         case "rename asset":
            try project.rename(key, to: new)

         case "remove asset":
            try project.remove(key)

         case "new sprite":
            try SpriteEdits.add_sprite(project, key, w, h)

         case "new grid":
            try GridEdits.add_grid(project, key, w, h, rows: step.texts("rows"), mirrors: step["mirrors"].flag == true)

         case "add images":
            return rows(try SpriteEdits.add_images(project, key, step.texts("images").map(PngFile.read),
                                                   animation: animation, at: step.integer("at"),
                                                   duration: number(step, "duration"),
                                                   names: step["names"].is_null ? nil : step.texts("names")))

         case "replace image":
            try SpriteEdits.replace_image(project, key, frame: number(step, "frame"),
                                          PngFile.read(step.text("image") ?? ""), name: step.text("name"))

         case "add sheet":
            return rows(try SpriteEdits.add_sheet(project, key, step.text("image") ?? "", animation: animation))

         case "durations":
            try SpriteEdits.set_durations(project, key, numbers(step, "rows"), number(step, "value"),
                                          animation: animation)

         case "flips":
            try SpriteEdits.set_flips(project, key, numbers(step, "rows"), number(step, "value"), animation: animation)

         case "duplicate":
            return rows(try SpriteEdits.duplicate_steps(project, key, numbers(step, "rows"), animation: animation))

         case "remove steps":
            try SpriteEdits.remove_steps(project, key, numbers(step, "rows"), animation: animation)

         case "move steps":
            return rows(try SpriteEdits.move_steps(project, key, numbers(step, "rows"), by: number(step, "value"),
                                                   animation: animation))

         case "loop":
            try SpriteEdits.set_loop(project, key, step["on"].flag == true, animation: animation)

         case "add animation":
            return .int(try SpriteEdits.add_animation(project, key, copy_of: step.integer("copy")))

         case "remove animation":
            try SpriteEdits.remove_animation(project, key, animation)

         case "stream":
            try SpriteEdits.set_stream(project, key, step["on"].flag == true)

         case "step table":
            try SpriteEdits.set_step_table(project, key, step["table"].is_null ? nil : numbers(step, "table"))

         case "resize":
            try SpriteEdits.resize(project, key, w, h)

         default:
            return try edit_grid(name, step, project)
      }

      return .null
   }

   private static func edit_grid(_ name: String, _ step: JsonObject, _ project: AssetProject) throws -> Json?
   {
      let (key, new) = (step.text("key") ?? "", step.text("new") ?? "")
      let row = step.text("row") ?? ""
      let fields = step.child("fields") ?? JsonObject()

      switch name
      {
         case "mirror":
            return .int(try GridEdits.set_right_mirrors_left(project, key, step["on"].flag == true))

         case "rename row":
            try GridEdits.rename_row(project, key, row, to: new)

         case "add row":
            try GridEdits.add_row(project, key, new, copy_of: step.text("row"))

         case "remove row":
            try GridEdits.remove_row(project, key, row)

         case "move row":
            try GridEdits.move_row(project, key, row, by: number(step, "value"))

         case "add grid animation":
            try GridEdits.add_animation(project, key, fields)

         case "set grid animation":
            try GridEdits.set_animation(project, key, number(step, "index"), fields)

         case "remove grid animation":
            try GridEdits.remove_animation(project, key, number(step, "index"))

         default:
            return nil
      }

      return .null
   }
}
