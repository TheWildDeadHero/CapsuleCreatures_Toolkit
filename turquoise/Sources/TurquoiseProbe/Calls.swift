import TurquoiseCore

/// The functions the parity script calls.
enum Calls
{
   /// The script language of the engine asked last; reading it anew for every request takes too long.
   private static var language: (engine: String, words: ScriptLanguage)?

   /// Runs one request.
   static func answer(_ request: JsonObject) throws -> Json
   {
      switch request.text("call")
      {
         case "page":
            let page = try CodePage(request.child("page") ?? JsonObject(), "page")
            return [.integers(page.glyph_codes), .integers(page.named_codes),
                    .integers([page.font_span.first, page.font_span.count])]

         case "encode":
            return try encode(request)

         case "tree":
            return try tree(request)

         case "events":
            return try EventCalls.compile(request)

         case "parse":
            let words = try script_language(request.text("engine") ?? "")
            var parser = try ScriptParser(request.text("source") ?? "", file: "x.cscript", words)
            return .array(JsonArray(try parser.declarations().map(Json.object)))

         case "scripts":
            return try ScriptCalls.compile(request, script_language(request.text("engine") ?? ""))

         case "tileset":
            return try TilesetCalls.edit(request)

         case "world edit":
            return try WorldEditCalls.edit(request)

         case "scripts page":
            return try ScriptsPageCalls.answer(request)

         case "project":
            return try ProjectCalls.answer(request)

         case let name? where name.hasPrefix(AssetCalls.PREFIX):
            return try AssetCalls.answer(String(name.dropFirst(AssetCalls.PREFIX.count)), request)

         case "sequence":
            return try WorldCalls.sequence(request)

         case "locations":
            return try WorldCalls.locations(request)

         case "section":
            return try WorldCalls.section(request)

         case "encounters":
            return try WorldCalls.encounters(request)

         case let name? where name.hasPrefix(AudioCalls.MARK):
            return try AudioCalls.answer(request, String(name.dropFirst(AudioCalls.MARK.count)))

         case "bestiary":
            return try BestiaryCalls.run(request)

         case "small maps":
            return try BestiaryCalls.small_maps(request)

         case "bestiary names":
            return try BestiaryCalls.names(request)

         case "battle":
            return try BattleCompilerCalls.compile(request)

         case "battle_edit":
            return try BattleEditCalls.edit(request)

         case "battle_bench":
            return try BattleEditCalls.check_scenario(request)

         case let name:
            throw DocumentError("unknown call \(name ?? "")")
      }
   }

   private static func script_language(_ engine: String) throws -> ScriptLanguage
   {
      if let language, language.engine == engine
      {
         return language.words
      }

      let words = ScriptLanguage(try ScriptMachine(engine: engine))
      language = (engine, words)
      return words
   }

   private static func encode(_ request: JsonObject) throws -> Json
   {
      let page = try CodePage(request.child("page") ?? JsonObject(), "page")
      let field = try TextFormat.field_placeholders(request.texts("field"))
      var markup = request["field"].is_null ? CodePage.Markup() : .field(field)
      markup.terms = request.child("terms") ?? JsonObject()
      markup.placeholders.formUnion(request.texts("placeholders"))
      let codes = try page.encode(request["text"], "text", request["markup"].flag == false ? nil : markup)
      return [.integers(codes), .string(page.decode(codes, field: field)),
              .strings(page.missing(in: request.text("text") ?? ""))]
   }

   private static func tree(_ request: JsonObject) throws -> Json
   {
      let world = request.child("world") ?? JsonObject()
      let maps = request.child("maps") ?? JsonObject()
      _ = try DisplayNames.advanced(world)

      guard var tree = try WorldTree(world: world, map_names: maps.keys) else
      {
         return .null
      }

      let resolved = JsonObject()

      for (name, map) in maps.entries
      {
         resolved[name] = .object(try tree.resolved_map(name, map.object ?? JsonObject(), map_path: "/w/maps/\(name)",
                                                        world_path: "/w/data/world.json"))
      }

      try tree.check_maps(maps.entries.map { ($0, $1.object ?? JsonObject()) })
      let sources = JsonObject()

      for (name, map) in maps.entries
      {
         let rules = try tree.resolve(name, map.object ?? JsonObject())
         sources[name] = .object(JsonObject(TreeProperty.ALL.compactMap { property in
            rules[property.key].map { (property.key, [value($0.value), .string($0.source)]) }
         }))
      }

      return [.object(resolved), .object(sources), .strings(tree.modules)]
   }

   private static func value(_ rule: RuleValue) -> Json
   {
      switch rule
      {
         case .one(let value):
            return value

         case .names(let names, _):
            return .strings(names)

         case .fades(let rules):
            return .array(JsonArray(rules.map { [.int($0.from), .int($0.to), .bool($0.white_out), .bool($0.white_in),
                                                 .string($0.text)] }))
      }
   }
}
