@testable import TurquoiseCore

/// Text box styles and their menus.
enum TextBoxCalls
{
   private static let TYPING_STEP = 23
   private static let MENU_STEP = 5

   /// Fonts compiled so far, by file, and the engine's window numbers; they don't change between requests.
   private static var fonts: [String: CompiledFont] = [:]
   private static var rules: TextWindowRules?

   private static func font(_ project: AssetProject, _ key: String) -> CompiledFont?
   {
      guard let path = AssetTables.fonts(project).first(where: { $0.label == key })?.path else
      {
         return nil
      }

      if fonts[path] == nil
      {
         fonts[path] = try? FontCompiler.load(path, project.page)
      }

      return fonts[path]
   }

   private static func rules(_ project: AssetProject) -> TextWindowRules
   {
      let found = rules ?? TextWindowRules(project.engine)
      rules = found
      return found
   }

   private static func digest(_ image: PixelImage?) -> Json { image.map(AssetEditCalls.digest) ?? .null }

   /// The pixels of every so many display frames and of the last one; all of them take too long.
   private static func digest(_ frames: [[UInt8]], every step: Int) -> Json
   {
      let kept = stride(from: 0, to: frames.count, by: step).map { frames[$0] } + frames.suffix(1)
      return AssetCalls.digest(kept.joined().map(Int.init))
   }

   // -- looking ------------------------------------------------------------------------------------------------------

   static func shown(_ name: String, _ step: JsonObject, _ project: AssetProject) throws -> Json?
   {
      let key = step.text("key") ?? ""
      let find = { try TextBoxStyles.find(project, key) }

      switch name
      {
         case "box styles":
            return [.strings(project.keys("text_box")), .int(TextBoxMigration.styles(project).count)]

         case "box checks":
            let style = try find()
            let box = TextBoxStyles.fit_box(style)
            let problems = TextBoxCheck.problems(style, project.source, font: font(project, style["font"].words),
                                                 keys: AssetTables.font_keys(project), rules(project))
            return [.strings(problems), .int(box.width), .int(box.lines)]

         case "box picture":
            let style = try find()
            let picture = TextBoxPicture(style, project.source)
            return [digest(picture.screen(nil)), digest(picture.arrow_strip)]

         case "box typing":
            return try typing(find(), step, project)

         case "menu run":
            return try menu(find(), step, project)

         case "line width":
            let codes = (step.array("codes")?.integers ?? [])
            return font(project, step.text("font") ?? "").map {
               .int(TextWidth.line(codes, $0, placeholders: placeholders(step)))
            } ?? .null

         default:
            return nil
      }
   }

   private static func placeholders(_ step: JsonObject) -> [Int: [Int]]
   {
      let entries = (step.child("placeholders") ?? JsonObject()).entries
      return Dictionary(uniqueKeysWithValues: entries.map { (Int($0) ?? 0, $1.array?.integers ?? []) })
   }

   private static func typing(_ style: JsonObject, _ step: JsonObject, _ project: AssetProject) throws -> Json
   {
      guard let font = font(project, style["font"].words), let keys = step.text("keys").flatMap(KeyPolicy.init) else
      {
         return .null
      }

      let controls = TextBoxStyles.control_fonts(style).compactMap { number, key in
         self.font(project, key).map { (number, $0) }
      }
      let run = TextRun(step.array("codes")?.integers ?? [], TextBoxStyles.settings(style, project.source), font, keys,
                        fonts: Dictionary(controls, uniquingKeysWith: { $1 }), placeholders: placeholders(step),
                        rules(project))
      let picture = TextBoxPicture(style, project.source)
      return [.int(run.w), .int(run.h), .int(run.frames.count), digest(run.frames, every: TYPING_STEP),
              .integers(run.waits),
              .integers(run.stops), .optional(run.done), .int(run.typed),
              digest(picture.screen(run.frames[run.stops[0]], width: run.w))]
   }

   private static func menu(_ style: JsonObject, _ step: JsonObject, _ project: AssetProject) throws -> Json
   {
      guard let font = font(project, style["font"].words) else
      {
         return .null
      }

      let items = (step.array("items")?.items ?? []).map { $0.array?.integers ?? [] }
      let run = try MenuRun(style, items, font, project.source, rules(project))
      let arrows = run.frames.compactMap(\.arrows).flatMap {
         [$0.shows_up ? 1 : 0, $0.shows_down ? 1 : 0, $0.up, $0.down]
      }
      return [.int(run.w), .int(run.h), digest(run.frames.map(\.pixels), every: MENU_STEP),
              .integers(run.frames.map(\.cursor)),
              .integers(run.frames.map(\.scroll)), .integers(arrows), .string(run.summary),
              digest(run.screen(step.integer("frame") ?? 0, project.source))]
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   static func edit(_ name: String, _ step: JsonObject, _ project: AssetProject) throws -> Json?
   {
      let (key, text, number) = (step.text("key") ?? "", step.text("text"), step.integer("value"))
      let group = step.text("group").flatMap(TextBoxField.Group.init) ?? .window
      let colors = step.array("colors")?.items.compactMap { Color8(manifest: $0) }

      switch name
      {
         case "add box": try TextBoxStyles.add(project, key, font: text, like: step.text("like"))
         case "rename box": try TextBoxStyles.rename(project, key, to: text ?? "")
         case "remove box": try TextBoxStyles.remove(project, key)
         case "box font": try TextBoxStyles.set_font(project, key, text)
         case "box control font": try TextBoxStyles.set_control_font(project, key, number ?? 0, text)
         case "box palette": try TextBoxStyles.set_palette(project, key, group, colors)
         case "box frame image": try TextBoxStyles.set_frame_image(project, key, text)
         case "box arrow gone": try TextBoxStyles.remove_arrow(project, key)
         case "box colors": try TextBoxStyles.set_preview_colors(project, key, colors ?? [])
         case "has menu": try MenuStyles.set_menu(project, key, step["value"].is_truthy)

         case "box setting":
            guard let field = TextBoxField.find(group, step.text("name") ?? "") else
            {
               return nil
            }

            let word = text.map { field.words.firstIndex(of: $0) ?? field.words.count }
            try TextBoxStyles.set(project, key, field, word ?? number)

         case "box arrow":
            try TextBoxStyles.set_arrow(project, key, text ?? "", height: number,
                                        steps: step.array("steps")?.integers ?? [], delay: step.integer("delay") ?? 0)

         case "box frame entries":
            let entries = step.array("entries")?.integers ?? []
            try TextBoxStyles.set_frame_entries(project, key, outer: entries[0], inner: entries[1])

         case "move old boxes":
            return .array(JsonArray(TextBoxMigration.run(project).map {
               [.string($0.name), .string($0.key), .strings($0.dropped)]
            }))

         case "menu setting":
            guard let field = MenuField.find(step.text("name") ?? "") else
            {
               return nil
            }

            try MenuStyles.set(project, key, field, step["value"])

         case "menu preview":
            guard let setting = MenuPreview.Setting(rawValue: step.text("name") ?? "") else
            {
               return nil
            }

            try MenuPreview.set(project, key, setting, step["value"])

         default:
            return nil
      }

      return .null
   }
}
