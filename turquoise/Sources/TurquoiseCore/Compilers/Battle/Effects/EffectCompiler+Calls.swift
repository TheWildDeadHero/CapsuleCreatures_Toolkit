/// The calls between the programs of effect code.
extension EffectCompiler
{
   private static let BLOCKS = ["then", "else", "body"]

   /// Every statement of a body and its blocks.
   static func all_statements(_ body: [JsonObject]) -> [JsonObject]
   {
      return body.flatMap { statement in
         [statement] + all_statements(BLOCKS.flatMap(statement.objects))
      }
   }

   private enum Visit
   {
      case open
      case done(depth: Int)
   }

   /// Finds the called subs; refuses calls in a circle and too deep ones, and says which subs may wait.
   func check_calls()
   {
      calls = programs.map { program in
         context = Context(label: program.label)

         return EffectCompiler.all_statements(program.body).filter { $0.text("stmt") == "call" }.compactMap { call in
            let name = call.text("sub") ?? ""

            guard let target = subs[SubKey(owner: program.owner, name: name)] else
            {
               error("unknown-sub", call, ["name": .string(name)])
               return nil
            }

            return target
         }
      }

      var visits: [Int: Visit] = [:]

      for program in programs
      {
         let depth = visit(program.index, [], &visits)

         if !program.is_sub, depth > EffectLanguage.CALL_DEPTH
         {
            context = Context(label: program.label)
            error("call-depth", program.node, ["depth": .int(depth), "limit": .int(EffectLanguage.CALL_DEPTH)])
         }
      }

      var waits: [Int: Bool] = [:]

      for index in programs.indices where programs[index].is_sub
      {
         programs[index].may_yield = does_wait(index, &waits)
      }
   }

   /// How deep the calls below a program are.
   private func visit(_ index: Int, _ path: [Int], _ visits: inout [Int: Visit]) -> Int
   {
      switch visits[index]
      {
         case .open:
            let cycle = path[path.firstIndex(of: index)!...] + [index]
            let names = cycle.map { programs[$0].node.text("sub") ?? programs[$0].hook }
            context = Context(label: programs[index].label)
            error("recursion", programs[index].node, ["cycle": .string(names.joined(separator: " -> "))])
            cyclic.formUnion(cycle)
            return 0

         case .done(let depth):
            return depth

         case nil:
            visits[index] = .open
            let depth = calls[index].reduce(0) { max($0, 1 + visit($1, path + [index], &visits)) }
            visits[index] = .done(depth: depth)
            return depth
      }
   }

   /// Whether a program, or a sub it calls, waits.
   private func does_wait(_ index: Int, _ known: inout [Int: Bool]) -> Bool
   {
      if let found = known[index]
      {
         return found
      }

      known[index] = false
      let found = EffectCompiler.does_wait(programs[index].body) || calls[index].contains { does_wait($0, &known) }
      known[index] = found
      return found
   }

   private static func does_wait(_ body: [JsonObject]) -> Bool
   {
      return all_statements(body).contains { statement in
         switch statement.text("stmt")
         {
            case "yield", "ask":
               return true

            case "switch":
               return ["ask", "pass"].contains(statement.text("mode"))

            case "repeat":
               return all_statements(statement.objects("body")).contains { $0.text("stmt") == "damage" }

            default:
               return false
         }
      }
   }
}
