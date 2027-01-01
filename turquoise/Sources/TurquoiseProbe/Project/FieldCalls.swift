import Foundation
@testable import TurquoiseCore

/// Field profiles and code pages.
enum FieldCalls
{
   private static let OWN = "own"

   static func profile(_ request: JsonObject) throws -> Json
   {
      let project = try Document.open(request.text("path") ?? "", schema: ProjectCalls.SCHEMA)

      if request["steps"].text == OWN
      {
         try FieldProfileFile.give_own(project, engine: request.text("engine") ?? "")
         try project.save()
      }

      guard let profile = try FieldProfileFile.open(project) else
      {
         return .null
      }

      var answers: [Json] = []
      let steps = request.get("steps", missing: []).array?.items ?? []
      let refused = ProjectCalls.refusals(steps)
      { step in
         try profile.edit("x") { answers.append(try change(profile.data, step.items)) }
      }
      let shown = ([nil] + FieldTree.parts(profile.data).map(Optional.some)).map { part in
         ProjectCalls.list(FieldTree.rows(profile.data, part: part)) {
            [.integers($0.path), .int($0.depth), .string($0.kind.rawValue), .string($0.label)]
         }
      }
      try profile.save()
      return [refused, .array(JsonArray(answers)), .array(JsonArray(shown)),
              ProjectCalls.list(FieldSteps.order(profile.data)) { [.string($0.name), .optional($0.hook)] },
              .strings(FieldSteps.no_step_on(profile.data)), .optional(FieldChecks.problem(profile.data))]
   }

   private static func change(_ data: JsonObject, _ step: [Json]) throws -> Json
   {
      let values = Array(step.dropFirst())
      let text = values.first?.text
      let place = values.first?.integer ?? 0
      let path = values.first?.array?.items.compactMap(\.integer) ?? []
      let part = values.last?.text

      switch step[0].text ?? ""
      {
         case "insert":
            return .integers(try FieldTree.insert(data, values[1], at: path, part: part))

         case "choice":
            return .integers(try FieldTree.insert(data, FieldTree.new_choice(values[1].text ?? ""), at: path,
                                                  part: part))

         case "branch":
            return .integers(try FieldTree.add_branch(data, values[1].text, at: path, part: part))

         case "condition":
            try FieldTree.set_condition(data, values[1].text ?? "", at: path, part: part)

         case "remove":
            try FieldTree.remove(data, at: path, part: part)

         case "move":
            return .integers(try FieldTree.move(data, by: values[1].integer ?? 0, at: path, part: part))

         case "add part":
            try FieldTree.add_part(data, text ?? "")

         case "remove part":
            try FieldTree.remove_part(data, text ?? "")

         case "style":
            try FieldSections.set_fade_style(data, text)

         case "fade":
            try FieldSections.set_fade_value(data, text ?? "", values[1])

         case "warp choice":
            try FieldSections.set_warp_choice(data, text ?? "", values[1].text ?? "")

         case "warp hooks":
            try FieldSections.set_warp_hooks(data, text ?? "", values[1].array?.items.compactMap(\.text) ?? [])

         case "warp hook":
            try FieldSections.set_warp_hook(data, text ?? "", values[1].text)

         case "load frames":
            try FieldSections.set_load_frames(data, place)

         case "load hook":
            try FieldSections.set_load_frame_hook(data, place, values[1].text)

         case "field runs":
            try FieldSections.set_field_runs(data, values[0].flag ?? false)

         case "fade in":
            try FieldSections.set_fade_in(data, text, values[1].integer ?? 0)

         case "starting":
            try FieldSections.set_warp_start(data, text)

         case "script hook":
            try FieldSections.set_script_hook(data, text ?? "", values[1].text)

         case "cell hook":
            try FieldSections.set_cell_hook(data, text ?? "", values[1].text)

         case "spotters":
            try FieldSections.set_spotters_stop(data, values[0].flag ?? false)

         case "intent":
            try FieldSections.set_intent(data, text)

         case "add step":
            return .int(try FieldSteps.add(data, FieldSteps.Item(name: text ?? "", hook: values[1].text)))

         case "remove step":
            try FieldSteps.remove(data, place)

         case "move step":
            return .int(try FieldSteps.move(data, place, by: values[1].integer ?? 0))

         default:
            try FieldSteps.set_no_step_on(data, values[0].array?.items.compactMap(\.text) ?? [])
      }

      return .null
   }

   static func code_page(_ request: JsonObject) throws -> Json
   {
      let engine = request.text("engine") ?? ""
      let project = try Document.open(request.text("path") ?? "", schema: ProjectCalls.SCHEMA)

      if request.has("own")
      {
         try GameCodePage.give_own(project, engine: engine, language: request.text("own"),
                                   replaces: request["replaces"].flag ?? false)
         try project.save()
      }

      guard try GameCodePage.path(project) != nil else
      {
         return .null
      }

      let page = try GameCodePage.open(project)
      let refused = ProjectCalls.refusals(request.get("steps", missing: []).array?.items ?? [])
      { step in
         let (code, text) = (step.items[1].integer ?? 0, step.items[1].text ?? "")

         switch step.items[0].text
         {
            case "set":
               try CodePageEdits.set(page, code, step.items[2].text ?? "")

            case "unset":
               try CodePageEdits.clear(page, code)

            case "alias":
               try CodePageEdits.set_alias(page, text, step.items[2].text ?? "")

            default:
               try CodePageEdits.remove_alias(page, text)
         }
      }
      try page.save()
      let found = try CodePageEdits.check(page.data)
      let font = try? GameCodePage.font(project, engine: engine)
      let glyphs = found.glyph_codes.map { code in
         found.characters[code].flatMap { font?.cell($0) }.map { .integers($0.map(Int.init)) } ?? Json.null
      }
      return [refused, ProjectCalls.list(try TextUse.all(project, engine: engine)) {
         [.string($0.place), .string($0.text), .bool($0.has_markup)]
      }, ProjectCalls.list(Array(try GameCodePage.missing(project, found, engine: engine).entries)) {
         [.string($0.0), .strings($0.1)]
      }, .array(JsonArray(glyphs)), .optional(GameCodePage.font_problem(project, found, engine: engine))]
   }
}
