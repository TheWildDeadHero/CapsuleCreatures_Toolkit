@testable import TurquoiseCore

/// Texts, text tables, fonts, and the lists of a manifest.
enum TextCalls
{
   /// The settings asked for last; reading them anew for every request takes too long.
   private static var kept: (path: String, settings: TextSettings)?

   private static func settings(_ path: String) throws -> TextSettings
   {
      if let kept, kept.path == path
      {
         return kept.settings
      }

      let engine = try EngineFolder.find(for: path)
      let settings = try TextSettings.read(for: path, page: AssetProject.game_page(for: path, engine: engine))
      kept = (path, settings)
      return settings
   }

   /// What belongs to a file's texts.
   static func files(_ request: JsonObject) throws -> Json
   {
      let path = request.text("path") ?? ""
      var problem: Json = .null
      var names: Json = .null

      do
      {
         let engine = try EngineFolder.find(for: path)
         let settings = try settings(path)
         names = [.string(settings.page.id), .strings(TextMarkup.names(settings, engine).sorted()),
                  .array(JsonArray(settings.stand_ins().sorted { $0.key < $1.key }.map {
                     [.int($0.key), .integers($0.value)]
                  })), .array(JsonArray(TextMarkup.controls(engine).map { [.string($0.markup),
                                                                           .string($0.description)] }))]
      }
      catch
      {
         problem = .string(words(for: error))
      }

      return [.optional(TextFiles.owner(of: path)), .optional(TextFiles.scripts(naming: path)),
              .optional(TextFiles.code_page(for: path)), problem, names]
   }

   private static func shown(_ fit: TextFit) -> Json
   {
      let lines = fit.lines.map { line -> Json in
         [.int(line.number), .int(line.width), .int(line.box), .bool(line.is_unsure), .string(line.text)]
      }
      return [.optional(fit.error), .integers(fit.codes), .array(JsonArray(lines)), .int(fit.box_width),
              .optional(fit.font)]
   }

   private static func digest(_ image: PixelImage) -> Json { AssetEditCalls.digest(image) }

   // -- tables -------------------------------------------------------------------------------------------------------

   static func edit_table(_ request: JsonObject) throws -> Json
   {
      let path = request.text("path") ?? ""
      let table = try TextTableEdits.open(path)
      let settings = try settings(path)

      return AssetEditCalls.steps(request, table, shown: [{ name, step in
         switch name
         {
            case "fit":
               return shown(TextFit(try TextTableEdits.entry(table, step.text("key") ?? ""), of: table, settings))

            case "table fit":
               let fit = TableFit(table, settings)
               return [.int(fit.checked), .int(fit.over), .int(fit.with_placeholders),
                       .strings(fit.problems.map(\.key))]

            case "screens":
               return try draw(table, settings, step)

            default:
               return nil
         }
      }], edits: [{ try edit(table, $0, $1) }])
   }

   private static func draw(_ table: Document, _ settings: TextSettings, _ step: JsonObject) throws -> Json
   {
      let fit = TextFit(try TextTableEdits.entry(table, step.text("key") ?? ""), of: table, settings)

      guard let path = fit.font else
      {
         return .null
      }

      let font = try settings.font(path)
      let screens = TextScreens(fit.codes, lines: step.integer("lines") ?? 1,
                                placeholders: settings.stand_ins()).screens

      return .array(JsonArray(screens.map { screen in
         let size = TextPicture.size(font, screen)
         var image = PixelImage(w: size.w, h: size.h, fill: TextPens.PREVIEW.color(TextPens.PREVIEW.background))
         TextPicture.draw(font, screen, 0, 0, .PREVIEW, on: &image)
         return digest(image)
      }))
   }

   private static func edit(_ table: Document, _ name: String, _ step: JsonObject) throws -> Json?
   {
      let (key, text) = (step.text("key") ?? "", step.text("text"))

      switch name
      {
         case "set text": try TextTableEdits.set_text(table, key, text ?? "")
         case "set wrap": try TextTableEdits.set_wrap(table, key, text ?? "")
         case "set text font": try TextTableEdits.set_text_font(table, key, text)
         case "add text": try TextTableEdits.add_text(table, key, text ?? "", wrap: step.text("wrap"))
         case "remove text": try TextTableEdits.remove_text(table, key)
         case "rename text": try TextTableEdits.rename_text(table, key, to: text ?? "")
         case "set language": try TextTableEdits.set_language(table, text)
         case "set font file": try TextTableEdits.set_font_file(table, key, text)

         case "set box":
            try TextTableEdits.set_box(table, font: text, width: step.integer("w"), lines: step.integer("h"))

         default:
            return nil
      }

      return .null
   }

   // -- fonts --------------------------------------------------------------------------------------------------------

   static func edit_font(_ request: JsonObject) throws -> Json
   {
      let path = request.text("path") ?? ""
      let font = try FontEdits.open(path)
      let page = try settings(path).page

      return AssetEditCalls.steps(request, font, shown: [{ name, step in
         switch name
         {
            case "glyphs":
               let rows = FontEdits.glyph_rows(font, page).map { row -> Json in
                  [.string(row.key), .optional(row.code), .int(row.width), .strings(row.rows)]
               }
               return [.array(JsonArray(rows)), .strings(FontEdits.missing_characters(font, page)),
                       .int(FontEdits.drawn_rows(font))]

            case "draw":
               let compiled = try FontEdits.compile(font, page)
               let codes = page.pieces(of: step.text("text") ?? "").flatMap { $0.codes ?? [] }
               return digest(TextPicture.whole(compiled, codes, .PREVIEW, margin: step.integer("w") ?? 0))

            default:
               return nil
         }
      }], edits: [{ name, step in
         let key = step.text("key") ?? ""
         let (x, y, value) = (step.integer("x") ?? 0, step.integer("y") ?? 0, step.integer("value"))

         switch name
         {
            case "set width": try FontEdits.set_width(font, key, value ?? 0)
            case "set pixel": try FontEdits.set_pixel(font, key, x, y, value ?? 0)
            case "set rows": try FontEdits.set_rows(font, key, step.texts("rows"))
            case "add glyph": try FontEdits.add_glyph(font, key, width: value)
            case "remove glyph": try FontEdits.remove_glyph(font, key)
            case "set cell": try FontEdits.set_cell(font, x, y)

            case "set metric":
               guard let metric = FontEdits.Metric(rawValue: key) else
               {
                  return nil
               }

               try FontEdits.set_metric(font, metric, value ?? 0)

            default:
               return nil
         }

         return .null
      }])
   }

   // -- the manifest's own texts and lists ----------------------------------------------------------------------------

   static func shown(_ name: String, _ step: JsonObject, _ project: AssetProject) throws -> Json?
   {
      let text = step.text("text") ?? ""

      switch name
      {
         case "text checks":
            return .strings(TextChecks.problems(text, columns: step.integer("w") ?? 0, rows: step.integer("h"),
                                                project.page))

         case "text pictures":
            return try pictures(text, step.text("names") ?? "", project)

         case "credits":
            let pages = TextChecks.credits(project, step.text("key") ?? "")
            let kept = TextChecks.format_credits(pages)
            return [listed(pages), .string(kept), listed(TextChecks.parse_credits(kept + text))]

         case "tables":
            return tables(project)

         case "check all":
            return try check(project)

         default:
            return nil
      }
   }

   private static func listed(_ pages: [CreditsEntry]) -> Json
   {
      return .array(JsonArray(pages.map { [.string($0.heading), .string($0.names)] }))
   }

   private static func pictures(_ text: String, _ names: String, _ project: AssetProject) throws -> Json
   {
      let font = try ScreenFont([Files.join(project.engine, ScreenFont.DEFAULT_FILE)], project.page)
      let empty = ScreenText(project.page, font)
      var (box, left, center, credits) = (empty, empty, empty, empty)
      box.print_in_box(text)
      left.print(text, 1, 1)
      center.print(text, 15, 8, .center)
      credits.print_credits(text, names)
      let problem = ScreenFont.problem([Files.join(project.engine, ScreenFont.DEFAULT_FILE)], project.page)
      return .array(JsonArray([box, left, center, credits].map { digest($0.image) } + [.optional(problem)]))
   }

   private static func tables(_ project: AssetProject) -> Json
   {
      let set = AssetTables.table_set(project)
      let open = set.compactMap { table in (try? JsonText.load(table.path)).map { (path: table.path, data: $0) } }
      let missing = AssetTables.missing_translations(open)
      let fallback = AssetTables.language(project, AssetTables.FALLBACK)

      return [.array(JsonArray(set.map {
                 [.string($0.path), .string($0.label), .string($0.language), .bool($0.is_listed)]
              })),
              .array(JsonArray(missing.map { language, keys in
                 [.string(language), .strings(keys),
                  .strings(AssetTables.fallback_keys(open, language, fallback: fallback))]
              })),
              .strings(AssetTables.languages(project)), .optional(AssetTables.language_problem(project)),
              .optional(AssetTables.build_language(project)),
              .array(JsonArray(AssetTables.fonts(project).map { [.string($0.label), .string($0.path)] }))]
   }

   private static func check(_ project: AssetProject) throws -> Json
   {
      let settings = try settings(project.document.path)
      let fit = try AssetCompiler.check(project.data, project.source, settings.game,
                                        language: AssetTables.build_language(project))
      return [.int(fit.assets), .int(fit.checked), .int(fit.over), .int(fit.with_placeholders),
              .array(JsonArray(fit.lines.map {
                 [.string($0.key), .int($0.line), .int($0.width), .int($0.box), .bool($0.is_unsure)]
              }))]
   }

   static func edit(_ name: String, _ step: JsonObject, _ project: AssetProject) throws -> Json?
   {
      let (key, text) = (step.text("key") ?? "", step.text("text"))

      switch name
      {
         case "set single": try TextChecks.set_text(project, key, text ?? "")

         case "set credits":
            let pages = (step.array("pages")?.items ?? []).compactMap(\.array?.texts)
            try TextChecks.set_credits(project, pages.map { CreditsEntry(heading: $0[0], names: $0[1]) }, key)

         case "add entry": return .string(try AssetTables.add(project, key, text ?? ""))
         case "remove entry": try AssetTables.remove(project, key, text ?? "")
         case "move entry": try AssetTables.move(project, key, text ?? "", by: step.integer("value") ?? 0)
         case "set manifest language": try AssetTables.set_language(project, key, text)
         default: return nil
      }

      return .null
   }
}
