/// The effect compiler's check of every source of the battle together: its problems and what each handler costs.
public struct LogicCheck
{
   private static let UNKNOWN_OWNER = "unknown-owner"
   private static let DUPLICATE_OWNER = "duplicate-owner"
   private static let SYNTAX = "syntax"

   /// A problem and its place; no file or line when it has none.
   public struct Problem: Equatable
   {
      public let file: String
      public let line: Int
      public let column: Int
      public let is_error: Bool
      public let code: String
      public let message: String

      /// The problem in one line with its place.
      public var text: String
      {
         let place = (file.isEmpty ? "logic" : file) + (line != 0 ? ":\(line):\(column)" : "")
         return "\(place): \(is_error ? "error" : "warning"): \(message)"
      }
   }

   /// What a handler costs, with the engine's limits.
   public struct Budget
   {
      /// Its place among the owner's handlers.
      public let index: Int

      /// The deepest stack, with the subs it calls.
      public let stack: Int
      public let stack_limit = EffectLanguage.EFFECT_STACK

      /// The most events of one run; of one step for a handler that may wait.
      public let events: Int
      public let events_limit: Int

      public let draws: Bool
      public let yields: Bool
      public let asks: Bool
      public let locals: Int
      public let locals_limit = EffectLanguage.EFFECT_LOCALS
   }

   public private(set) var problems: [Problem] = []

   /// The compiler after its run, or nil when a source cannot be read.
   private var compiler: EffectCompiler?

   // -- the check ----------------------------------------------------------------------------------------------------

   /// The check of the battle's sources as they are now.
   public static func of(_ project: BattleProject) -> LogicCheck
   {
      let revisions = project.revisions

      if let known = project.checked_logic, known.revisions == revisions
      {
         return known.result
      }

      let result = LogicCheck(project)
      project.checked_logic = (revisions, result)
      return result
   }

   /// Why a source cannot be read, or nil.
   public static func source_problem(_ project: BattleProject, _ path: String) throws -> Problem?
   {
      let source = try project.effect_source(path)

      guard (try? project.logic_source(path)) == nil else
      {
         return nil
      }

      do
      {
         _ = try EffectParser.parse(EffectSource.text(of: source), path)
         return nil
      }
      catch let error as ScriptError
      {
         return Problem(file: path, line: error.line, column: error.column, is_error: true, code: SYNTAX,
                        message: error.reason)
      }
   }

   private init(_ project: BattleProject)
   {
      problems = project.effect_paths.compactMap { try? LogicCheck.source_problem(project, $0) }

      guard problems.isEmpty, let sources = try? project.logic_sources(),
            let catalog = try? LogicNames.catalog(project) else
      {
         return
      }

      // All owners compile as one unit; each file's lines are moved past those of the files before it, so that a
      // problem's line tells its file.
      var places = EffectPlaces()
      var starts: [(line: Int, path: String)] = []
      var nodes: [JsonObject] = []
      var seen: [OwnerKey: String] = [:]
      var line = 0

      for source in sources
      {
         starts.append((line, source.path))
         places.merge(source.places, lines_before: line)
         line += source.line_count

         for owner in source.owners
         {
            check(owner, of: source, project, &seen)
            nodes.append(owner.node)
         }
      }

      let compiler = EffectCompiler(nodes, catalog, "", places).run()
      self.compiler = compiler

      problems += compiler.diagnostics.map { found in
         let start = starts.last { found.line > $0.line }
         return Problem(file: start?.path ?? "", line: found.line - (start?.line ?? 0), column: found.column,
                        is_error: found.is_error, code: found.code, message: found.reason)
      }

      let order = Dictionary(uniqueKeysWithValues: Set(project.effect_paths).map { path in
         (path, project.effect_paths.firstIndex(of: path)!)
      })
      problems = problems.enumerated().map { index, problem in
         ((order[problem.file] ?? order.count, problem.line, problem.column, index), problem)
      }.sorted { $0.0 < $1.0 }.map(\.1)
   }

   private mutating func check(_ owner: LogicSource.Owner, of source: LogicSource, _ project: BattleProject,
                               _ seen: inout [OwnerKey: String])
   {
      let key = OwnerKey(owner.kind, owner.name)
      let name = JsonText.repr(owner.name)
      let report = { (code: String, message: String) in
         Problem(file: source.path, line: owner.line, column: 1, is_error: true, code: code, message: message)
      }

      if let other = seen[key]
      {
         problems.append(report(LogicCheck.DUPLICATE_OWNER, "\(owner.kind) \(name) has logic twice (also in \(other))"))
      }

      seen[key] = source.path

      if let list = LogicOwners.KIND_LISTS[owner.kind], !project.names_of(list).contains(owner.name)
      {
         problems.append(report(LogicCheck.UNKNOWN_OWNER, "logic of an unknown \(owner.kind) \(name) (not in the " +
                                                          "battle manifest's \(list))"))
      }
   }

   // -- budgets ------------------------------------------------------------------------------------------------------

   /// What each member of an owner costs, or nil while the code has errors.
   public static func budgets(_ project: BattleProject, _ reference: String) throws -> [Budget]?
   {
      let checked = of(project)

      guard let compiler = checked.compiler, compiler.errors.isEmpty else
      {
         return nil
      }

      let (source, index) = try LogicOwners.place(project, reference)
      let programs = Dictionary(uniqueKeysWithValues: compiler.programs.map { (ObjectIdentifier($0.node), $0) })

      return source.owners[index].node.objects("handlers").enumerated().compactMap { index, handler in
         guard !handler.has("point") else
         {
            // A point's code has no program and causes no events.
            return Budget(index: index, stack: 0, events: 0, events_limit: EffectLanguage.HOOK_EVENT_BUDGET,
                          draws: false, yields: false, asks: false, locals: 0)
         }

         return programs[ObjectIdentifier(handler)].map { program in
            let has = { (flag: Int) in program.flags & flag != 0 }
            return Budget(index: index, stack: program.max_stack, events: program.events,
                          events_limit: program.may_yield ? EffectLanguage.EVENTS_PER_STEP
                                                          : EffectLanguage.HOOK_EVENT_BUDGET,
                          draws: has(EffectProgram.RANDOM), yields: has(EffectProgram.YIELDS),
                          asks: has(EffectProgram.ASKS), locals: program.locals)
         }
      }
   }

   // -- what an expression can be ------------------------------------------------------------------------------------

   /// The parts of a handler's path: "handlers" and its place.
   private static let HANDLER_PATH = 2

   /// The values an expression of a handler can have, or nil when that is not known.
   /// - Parameters:
   ///   - path: The expression's path in the owner's tree.
   ///   - text: An expression to try at that place instead.
   public static func range(_ project: BattleProject, _ reference: String, _ path: [Json],
                            _ text: String? = nil) throws -> ValueRange?
   {
      let tree = try LogicOwners.tree(project, reference)

      guard path.count > HANDLER_PATH, path[0].text == "handlers",
            let handler = try? LogicTree.node(tree, Array(path.prefix(HANDLER_PATH))).object,
            let expression = try? text.map(LogicTree.expression) ?? LogicTree.node(tree, path),
            let catalog = try? LogicNames.catalog(project) else
      {
         return nil
      }

      let compiler = EffectCompiler([], catalog)
      let hook = handler.text("on") ?? handler.text("phase") ?? ""
      compiler.context.is_point = handler.has("point")
      compiler.context.hook = handler.text("point") ?? hook
      compiler.context.spec = handler.has("point") ? nil : EffectHooks.hook(hook)

      let first = Array(path.prefix(HANDLER_PATH)) + ["body"]
      _ = declare(compiler, handler.array("body"), at: first, until: Array(path.dropLast()))
      return compiler.range(of: expression)
   }

   private static func declare(_ compiler: EffectCompiler, _ name: String?, _ kind: String, _ range: ValueRange?)
   {
      if let name
      {
         _ = compiler.locals.add(name, kind, range, places: 1)
      }
   }

   /// Makes the locals known that the statements before a place declare. Says whether it reached the place.
   private static func declare(_ compiler: EffectCompiler, _ body: JsonArray?, at path: [Json],
                               until stop: [Json]) -> Bool
   {
      for (index, value) in (body?.items ?? []).enumerated()
      {
         let here = path + [.int(index)]

         guard here != stop else
         {
            return true
         }

         guard let node = value.object else
         {
            continue
         }

         let word = node.text("stmt") ?? ""

         switch word
         {
            case "let":
               declare(compiler, node.text("name"), "int", compiler.range(of: node["value"]))

            case "for":
               declare(compiler, node.text("var"), "battler", ValueRange(0, EffectLanguage.MAX_BATTLERS - 1))

            case "ask":
               declare(compiler, node.text("into"), "int", nil)

            case "assign":
               // It no longer has only its first value.
               node.child("target")?.text("name").map { compiler.locals.forget_range(of: $0) }

            default:
               break
         }

         for key in LogicTree.STATEMENT_BLOCKS[word] ?? []
         {
            if let block = node.array(key), declare(compiler, block, at: here + [.string(key)], until: stop)
            {
               return true
            }
         }
      }

      return false
   }
}
