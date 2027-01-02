import TurquoiseCore

/// What the Scripts page does, for the comparison with the Python editor.
enum ScriptsPageCalls
{
   /// What was read for the manifest asked last; reading it anew for every request takes too long.
   private static var last: (path: String, project: ScriptProject, surroundings: ScriptSurroundings, check: ScriptCheck)?

   static func answer(_ request: JsonObject) throws -> Json
   {
      let path = request.text("path") ?? ""

      if last?.path != path
      {
         let project = try ScriptProject.open(path)
         let surroundings = try ScriptSurroundings(project.manifest, at: path, engine: request.text("engine") ?? "")
         last = (path, project, surroundings, surroundings.check(project.manifest, project.texts))
      }

      guard let (_, project, surroundings, check) = last else
      {
         return .null
      }

      switch request.text("do")
      {
         case "outline":
            let items = ScriptOutline.Kind.DECLARED.flatMap { kind in
               (check.outline.items[kind] ?? []).map {
                  [.string(kind.rawValue), .string($0.name), .string($0.file), .int($0.line), .string($0.detail)] as Json
               }
            }
            return [.string(check.summary), .array(JsonArray(items))]

         case "complete":
            return .strings(ScriptWords(surroundings.language).completions(request.text("text") ?? "", check.names))

         default:
            // Each change starts from the files again.
            let changed = try ScriptProject.open(project.path)
            try change(changed, surroundings, check.outline, request)
            return [.string(PlainJson.format(.object(changed.manifest))),
                    .strings(changed.sources.map { changed.texts[$0] ?? "" })]
      }
   }

   private static func change(_ project: ScriptProject, _ surroundings: ScriptSurroundings, _ outline: ScriptOutline,
                              _ request: JsonObject) throws
   {
      let (old, new) = (request.text("old") ?? "", request.text("new") ?? "")

      switch request.text("do")
      {
         case "rename":
            _ = try project.rename(old, to: new, surroundings.language, outline)

         case "declare":
            var wanted = ScriptProject.Declaration()
            wanted.is_variable = true
            wanted.name = new
            wanted.source = request.text("source") ?? ""
            wanted.lifetime = request.text("lifetime") ?? ""
            wanted.type = "u16"
            wanted.range = (1, 9)
            try project.declare(wanted, surroundings.language, outline)

         case "rename placeholder":
            try project.rename_placeholder(old, to: new, surroundings)

         case "remove placeholder":
            try project.remove_placeholder(old, surroundings.language)

         case "move placeholder":
            try project.move_placeholder(old, by: request.integer("step") ?? 0)

         case "term":
            try project.set_term(new.isEmpty ? old : new, word: old, plural: new, surroundings.page)

         default:
            try project.remove_term(old, surroundings.language)
      }
   }
}
