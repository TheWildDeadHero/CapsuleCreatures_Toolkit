/// Checks effect code against the names of a structure and turns it into the engine's instructions (the engine's
/// tools/effect_compiler.py, Compiler).
public final class EffectCompiler
{
   /// What is compiled now.
   struct Context
   {
      var label = ""
      var owner_kind = ""
      var owner_name = ""
      var hook = ""
      var spec: EffectHook?
      var may_yield = false
      var is_handler = false
      var is_sub = false
      var is_point = false
      var file = ""

      /// How many loops the statement is in.
      var repeats = 0

      var is_pure: Bool { spec?.is_pure ?? false }
   }

   /// A handler of a point of the ruleset.
   struct PointHandler
   {
      let owner: Int
      let point: String
      let node: JsonObject
      let label: String
      var code: PurePointCode?
   }

   /// Problems that name their program themselves.
   private static let LABELLED: Set = ["too-many-locals", "stack-depth", "hook-budget", "step-budget", "program-size"]

   let catalog: EffectCatalog
   private let nodes: [JsonObject]
   private let file: String
   private let places: EffectPlaces

   public private(set) var diagnostics: [EffectDiagnostic] = []
   public internal(set) var owners: [EffectOwner] = []
   public internal(set) var programs: [EffectProgram] = []
   var points: [PointHandler] = []

   /// A sub's owner and name.
   struct SubKey: Hashable
   {
      let owner: Int
      let name: String
   }

   var subs: [SubKey: Int] = [:]

   /// The programs each program calls, and the programs that call themselves.
   var calls: [[Int]] = []
   var cyclic: Set<Int> = []

   private var warned: Set<Warning> = []

   private struct Warning: Hashable
   {
      let code: String
      let node: ObjectIdentifier?
   }

   /// The program that is written now, its locals and what it is.
   var program: EffectProgram
   var locals = EffectLocals()
   var context = Context()

   /// The statement that is compiled, for the places of problems.
   var statement_node: JsonObject?

   /// What programs and hooks cost, by depth.
   struct DepthKey: Hashable
   {
      let name: String
      let depth: Int
   }

   var program_costs: [DepthKey: EffectSegments] = [:]
   var hook_costs: [DepthKey: Int] = [:]

   init(_ owners: [JsonObject], _ catalog: EffectCatalog, _ file: String = "", _ places: EffectPlaces = EffectPlaces())
   {
      nodes = owners
      self.catalog = catalog
      self.file = file
      self.places = places
      program = EffectProgram(-1, owner: 0, label: "", JsonObject(), is_sub: false, hook: "")
   }

   /// The errors so far.
   public var errors: [EffectDiagnostic] { diagnostics.filter(\.is_error) }

   // -- problems -----------------------------------------------------------------------------------------------------

   private func report(_ code: String, _ node: JsonObject?, _ fields: [String: Json], is_error: Bool)
   {
      let place = node.flatMap(places.place) ?? statement_node.flatMap(places.place)
      let prefix = context.label.isEmpty || EffectCompiler.LABELLED.contains(code) ? "" : "\(context.label): "
      let own_file = node.flatMap(places.file) ?? (context.file.isEmpty ? file : context.file)
      diagnostics.append(EffectDiagnostic(code: code, is_error: is_error,
                                          reason: prefix + EffectMessages.text(code, fields), file: own_file,
                                          line: place?.line ?? 0, column: place?.column ?? 0))
   }

   func error(_ code: String, _ node: JsonObject?, _ fields: [String: Json] = [:])
   {
      report(code, node, fields, is_error: true)
   }

   /// Reports a problem that is no error, once for each part.
   func warn(_ code: String, _ node: JsonObject?, _ fields: [String: Json] = [:])
   {
      if warned.insert(Warning(code: code, node: node.map(ObjectIdentifier.init))).inserted
      {
         report(code, node, fields, is_error: false)
      }
   }

   // -- names --------------------------------------------------------------------------------------------------------

   /// A name's number in a list of the structure; 0 when it is unknown, which is reported.
   func number(_ list: String, _ name: String, _ node: JsonObject?, _ what: String,
               limit: Int = EffectLanguage.MAX_ID8) -> Int
   {
      guard catalog.has(list) else
      {
         error("no-list", node, ["list": .string(list), "name": .string(name)])
         return 0
      }

      guard let found = catalog.number(list, name) else
      {
         error("unknown-id", node, ["what": .string(what), "name": .string(name)])
         return 0
      }

      guard found <= limit else
      {
         error("id-range", node, ["what": .string(what), "name": .string(name), "id": .int(found),
                                  "limit": .int(limit)])
         return 0
      }

      return found
   }

   /// The number of a text: one of the owner's own, or one of the structure's.
   func text_number(_ name: String, _ node: JsonObject) -> Int
   {
      return catalog.own_text(context.owner_kind, context.owner_name, name) ??
             number("texts", name, node, "text", limit: EffectLanguage.MAX_ID16)
   }

   // -- the whole compile --------------------------------------------------------------------------------------------

   /// Checks and compiles everything.
   @discardableResult
   func run() -> EffectCompiler
   {
      var seen: Set<OwnerKey> = []

      for node in nodes where node.has("owner")
      {
         declare(node, &seen)
      }

      check_calls()

      for index in programs.indices
      {
         generate(index)
      }

      for index in points.indices
      {
         generate_point(index)
      }

      context = Context()

      if errors.isEmpty
      {
         link()
      }

      return self
   }

   /// Whether an owner's member is code.
   private static func is_member(_ node: JsonObject) -> Bool { node.text("stmt") != "comment" }

   /// Registers an owner and its members.
   private func declare(_ node: JsonObject, _ seen: inout Set<OwnerKey>)
   {
      let kind = node.child("owner")?.text("kind") ?? ""
      let name = node.child("owner")?.text("name") ?? ""
      let index = owners.count
      let shown = "\(kind) \(ConditionTemplates.quoted(name))"
      let named: [String: Json] = ["kind": .string(kind), "name": .string(name)]
      context = Context(label: shown)

      if !seen.insert(OwnerKey(kind, name)).inserted
      {
         error("duplicate-owner", node, named)
      }

      var id = kind == EffectLanguage.GLOBAL_KIND ? owners.count { $0.kind == kind } : 0

      if let list = EffectLanguage.OWNER_KINDS[kind]
      {
         if let list, let found = catalog.number(list, name)
         {
            id = found
         }
         else if let list
         {
            error("unknown-owner", node, named.merging(["list": .string(list)]) { $1 })
         }
      }
      else
      {
         error("syntax", node, ["text": .string("unknown owner kind \(JsonText.repr(kind))")])
      }

      let tags = node.texts("tags")
      let mask = tags.reduce(0) { $0 | 1 << number("tags", $1, node, "tag") }

      if tags.count > EffectLanguage.MAX_TAGS
      {
         error("too-many-tags", node, ["limit": .int(EffectLanguage.MAX_TAGS)])
      }

      owners.append(EffectOwner(node: node, kind: kind, name: name, id: id, tags: mask & BattleChecks.U16_MAX,
                                flags: node["announce"].is_truthy ? EffectOwner.ANNOUNCE : 0))
      let members = node.objects("handlers").filter(EffectCompiler.is_member)

      for member in members where member.has("sub")
      {
         let sub = member.text("sub")!
         let key = SubKey(owner: index, name: sub)

         guard subs[key] == nil else
         {
            error("duplicate-sub", member, ["name": .string(sub)])
            continue
         }

         subs[key] = programs.count
         programs.append(EffectProgram(programs.count, owner: index, label: "\(shown) sub \(sub)", member,
                                       is_sub: true, hook: ""))
      }

      for member in members where !member.has("sub")
      {
         declare_handler(member, index, shown)
      }
   }

   private func declare_handler(_ member: JsonObject, _ owner: Int, _ shown: String)
   {
      let kind = owners[owner].kind

      if let point = member.text("point")
      {
         guard let number = catalog.points.keys.firstIndex(of: point) else
         {
            return error("unknown-point", member, ["name": .string(point)])
         }

         owners[owner].handlers.append(EffectOwner.Handler(hook: number, flags: EffectOwner.HANDLER_POINT,
                                                           program: points.count))
         return points.append(PointHandler(owner: owner, point: point, node: member, label: "\(shown) point \(point)"))
      }

      let is_hook = member.has("on")
      let hook = member.text("on") ?? member.text("phase") ?? ""
      let is_per_foe = member[EffectHooks.PER_FOE_WORD].is_truthy
      let is_move = kind == "move"

      if member.has("phase"), !is_move
      {
         return error("phase-owner", member, ["phase": .string(hook)])
      }

      if is_hook
      {
         guard let spec = EffectHooks.hook(hook) else
         {
            return error("unknown-hook", member, ["name": .string(hook)])
         }

         guard !is_move else
         {
            return error("move-hook", member, ["phases": .string(BattleChecks.listed(EffectHooks.MOVE_PHASES)),
                                               "hook": .string(hook)])
         }

         guard spec.owners.contains(kind) else
         {
            return error("hook-owner", member, ["kind": .string(kind), "hook": .string(hook)])
         }

         guard !is_per_foe || EffectHooks.PER_FOE_HOOKS.contains(hook) else
         {
            return error("per-foe", member, ["hook": .string(hook)])
         }
      }

      var made = EffectProgram(programs.count, owner: owner, label: "\(shown) \(is_hook ? "on " : "")\(hook)", member,
                               is_sub: false, hook: hook)
      made.may_yield = is_move && EffectHooks.YIELD_PHASES.contains(hook) ||
                       EffectLanguage.CONDITION_KINDS.contains(kind) && EffectHooks.YIELD_HOOKS.contains(hook)
      owners[owner].handlers.append(EffectOwner.Handler(hook: EffectHooks.number(hook)!,
                                                        flags: is_per_foe ? EffectOwner.HANDLER_PER_FOE : 0,
                                                        program: programs.count))
      programs.append(made)
   }

   // -- one program --------------------------------------------------------------------------------------------------

   private func generate(_ index: Int)
   {
      program = programs[index]
      locals = EffectLocals()
      let owner = owners[program.owner]
      context = Context(label: program.label, owner_kind: owner.kind, owner_name: owner.name, hook: program.hook,
                        spec: EffectHooks.hook(program.hook), may_yield: program.may_yield,
                        is_handler: !program.is_sub, is_sub: program.is_sub,
                        file: places.file(of: program.node) ?? "")
      let end = program.assembler.label()

      if program.node.has("when")
      {
         statement_node = program.node
         jump_when_false(program.node["when"], end)
      }

      body(program.body)
      program.assembler.place(end)
      program.assembler.emit(program.is_sub ? "Ret" : "End")
      program.own_locals = locals.most
      program.code = program.assembler.finished()

      if program.code.count > EffectLanguage.MAX_PROGRAM_BYTES
      {
         error("program-size", program.node, ["label": .string(program.label), "count": .int(program.code.count),
                                              "limit": .int(EffectLanguage.MAX_PROGRAM_BYTES)])
      }

      statement_node = nil
      programs[index] = program
   }

   /// Checks a point's handler and makes its code without side effects.
   private func generate_point(_ index: Int)
   {
      let handler = points[index]
      program = EffectProgram(-1, owner: handler.owner, label: handler.label, handler.node, is_sub: false,
                              hook: handler.point)
      locals = EffectLocals()
      context = Context(label: handler.label, owner_kind: owners[handler.owner].kind, hook: handler.point,
                        is_point: true)
      statement_node = handler.node
      points[index].code = PurePointReader(self).handler(handler.node)
      statement_node = nil
   }

   /// The code without side effects of one point handler, checked on its own.
   static func point_code(_ node: JsonObject, _ catalog: EffectCatalog) throws -> PurePointCode
   {
      let point = node.text("point") ?? ""
      let compiler = EffectCompiler([], catalog)
      compiler.context = Context(label: "point \(point)", hook: point, is_point: true)
      let code = PurePointReader(compiler).handler(node)
      let errors = compiler.errors

      guard errors.isEmpty else
      {
         throw ScriptError(errors.map { "\($0.severity): \($0.reason)" }.joined(separator: "; "))
      }

      return code
   }
}
