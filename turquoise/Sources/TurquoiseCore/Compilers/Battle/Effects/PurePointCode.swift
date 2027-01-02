/// The code of a point's handler, which only reads and changes the point's value (the engine's
/// tools/effect_compiler.py, pure IR).
public struct PurePointCode
{
   /// An expression.
   indirect enum Expression
   {
      case number(Int)
      case local(String)

      /// The point's value.
      case value

      /// A field of what the code runs on, or a yes-or-no question about it.
      case read(ref: Int, subject: Int, argument: Int)
      case has(kind: Int, subject: Int, id: Int)

      case operation(String, [Expression])
      case call(String, [Expression])
   }

   /// A statement.
   indirect enum Statement
   {
      case set(String, Expression)
      case choice(Expression, then: [Statement], otherwise: [Statement])
      case modify(mode: Int, Expression)
      case finish
   }

   /// What a handler asks for.
   public enum Question
   {
      case field(ref: String, subject: Int, argument: Int)
      case has(kind: String, subject: Int, id: Int)
   }

   var condition: Expression?
   var body: [Statement] = []

   /// Runs the handler as the engine does.
   /// - Parameter answer: The answer to a question about what the code runs on.
   public func run(_ value: Int, _ answer: @escaping (Question) -> Int) -> Int
   {
      var runner = Runner(value: value, answer: answer)

      if let condition, runner.evaluate(condition) == 0
      {
         return value
      }

      _ = runner.run(body)
      return runner.value
   }

   private struct Runner
   {
      private typealias Language = EffectLanguage

      var value: Int
      let answer: (Question) -> Int
      var locals: [String: Int] = [:]

      init(value: Int, answer: @escaping (Question) -> Int)
      {
         self.value = value
         self.answer = answer
      }

      /// Runs statements; true after one that ends the handler.
      mutating func run(_ statements: [Statement]) -> Bool
      {
         for statement in statements
         {
            switch statement
            {
               case .set(let name, let expression):
                  locals[name] = evaluate(expression)

               case .choice(let condition, let then, let otherwise):
                  if run(evaluate(condition) != 0 ? then : otherwise)
                  {
                     return true
                  }

               case .modify(let mode, let expression):
                  let number = evaluate(expression)
                  value = [Runner.scale(value, number), Language.saturated(value + number), number][mode]

               case .finish:
                  return true
            }
         }

         return false
      }

      private static func scale(_ value: Int, _ factor: Int) -> Int
      {
         return Language.saturated(Language.product(value, factor) >> Language.Q8_SHIFT)
      }

      func evaluate(_ expression: Expression) -> Int
      {
         switch expression
         {
            case .number(let number):
               return number

            case .local(let name):
               return locals[name] ?? 0

            case .value:
               return value

            case .read(let ref, let subject, let argument):
               return Language.saturated(answer(.field(ref: EffectReferences.REFS[ref], subject: subject,
                                                       argument: argument)))

            case .has(let kind, let subject, let id):
               return answer(.has(kind: EffectReferences.HAS_KINDS[kind], subject: subject, id: id)) != 0 ? 1 : 0

            case .operation(let word, let arguments):
               return operate(word, arguments)

            case .call(let name, let arguments):
               return call(name, arguments.map(evaluate))
         }
      }

      private func operate(_ word: String, _ arguments: [Expression]) -> Int
      {
         let a = evaluate(arguments[0])
         let is_true = { (found: Bool) in found ? 1 : 0 }

         switch word
         {
            case "and":
               return is_true(a != 0 && evaluate(arguments[1]) != 0)

            case "or":
               return is_true(a != 0 || evaluate(arguments[1]) != 0)

            case "not":
               return is_true(a == 0)

            case "neg":
               return Language.saturated(-a)

            default:
               break
         }

         let b = evaluate(arguments[1])
         let shift = max(0, min(Language.MAX_SHIFT, b))

         switch word
         {
            case "+":
               return Language.saturated(a + b)

            case "-":
               return Language.saturated(a - b)

            case "*":
               return Language.saturated(Language.product(a, b))

            case "/":
               return b == 0 ? 0 : Language.saturated(a / b)

            case "%":
               return b == 0 ? 0 : a % b

            case "<<":
               return Language.saturated(a << shift)

            case ">>":
               return a >> shift

            case "==":
               return is_true(a == b)

            case "!=":
               return is_true(a != b)

            case "<":
               return is_true(a < b)

            case "<=":
               return is_true(a <= b)

            case ">":
               return is_true(a > b)

            default:
               return is_true(a >= b)
         }
      }

      private func call(_ name: String, _ values: [Int]) -> Int
      {
         switch name
         {
            case "min":
               return values.min()!

            case "max":
               return values.max()!

            case "clamp":
               return max(values[1], min(values[2], values[0]))

            case "abs":
               return Language.saturated(abs(values[0]))

            case "scale":
               return Runner.scale(values[0], values[1])

            default:
               let table = values.dropFirst()
               return table[table.startIndex + max(0, min(table.count - 1, values[0]))]
         }
      }
   }
}

/// Makes the code of a point's handler from its tree.
struct PurePointReader
{
   private typealias Expression = PurePointCode.Expression
   private typealias Statement = PurePointCode.Statement

   private let compiler: EffectCompiler

   init(_ compiler: EffectCompiler) { self.compiler = compiler }

   func handler(_ node: JsonObject) -> PurePointCode
   {
      var blocks: [Set<String>] = [[]]
      let condition = node.has("when") ? expression(node["when"], blocks) : nil
      return PurePointCode(condition: condition, body: body(node.objects("body"), &blocks))
   }

   private func error(_ code: String, _ node: JsonObject?, _ fields: [String: Json])
   {
      compiler.error(code, node, fields)
   }

   private func body(_ statements: [JsonObject], _ blocks: inout [Set<String>]) -> [Statement]
   {
      blocks.append([])
      let found = statements.compactMap { statement($0, &blocks) }
      blocks.removeLast()
      return found
   }

   private func statement(_ node: JsonObject, _ blocks: inout [Set<String>]) -> Statement?
   {
      let word = node.text("stmt") ?? ""

      switch word
      {
         case "let":
            let name = node.text("name")!

            if blocks.contains(where: { $0.contains(name) })
            {
               error("redeclared", node, ["name": .string(name)])
            }

            let value = expression(node["value"], blocks)
            blocks[blocks.count - 1].insert(name)
            return .set(name, value)

         case "assign":
            guard let name = node.child("target")?.text("name") else
            {
               error("pure", node, ["what": "writing a ref"])
               return nil
            }

            guard blocks.contains(where: { $0.contains(name) }) else
            {
               error("undeclared", node, ["name": .string(name)])
               return nil
            }

            let value = expression(node["value"], blocks)
            let sign = node.text("op")!
            return .set(name, sign == "=" ? value : .operation(String(sign.first!), [.local(name), value]))

         case "if":
            let condition = expression(node["cond"], blocks)
            let then = body(node.objects("then"), &blocks)
            return .choice(condition, then: then, otherwise: body(node.objects("else"), &blocks))

         case "modify":
            let mode = EffectLanguage.MODIFY_MODES.firstIndex(of: node.text("mode") ?? "") ?? 0
            let given = node["value"]

            // A whole number means that many times.
            if mode == 0, let number = EffectCompiler.number(given)
            {
               return .modify(mode: mode, .number(EffectLanguage.product(number, EffectLanguage.Q8_ONE)))
            }

            return .modify(mode: mode, expression(given, blocks))

         case "return":
            return .finish

         case "comment":
            return nil

         default:
            error("pure", node, ["what": .string("`\(word)`")])
            return nil
      }
   }

   private func expression(_ given: Json, _ blocks: [Set<String>], expecting expected: String? = nil) -> Expression
   {
      if let number = EffectCompiler.number(given)
      {
         return .number(EffectLanguage.saturated(number))
      }

      guard let node = given.object else
      {
         error("syntax", nil, ["text": .string("not an expression: \(JsonText.repr(given))")])
         return .number(0)
      }

      if let decimal = node.text("dec")
      {
         return .number(EffectLanguage.decimal_q8(decimal))
      }

      if let name = node.text("name")
      {
         let is_local = blocks.contains { $0.contains(name) }
         return is_local ? .local(name) : .number(compiler.name_value(node, expecting: expected).number ?? 0)
      }

      if let subject = node.text("subject")
      {
         return battler("battler", subject)
      }

      if node.has("ref")
      {
         return reference(node)
      }

      if node.has("call")
      {
         return call(node, blocks, expecting: expected)
      }

      let word = node.text("op")!
      let arguments = EffectCompiler.arguments(node)

      guard arguments.count > 1 else
      {
         return .operation(word, [expression(arguments[0], blocks)])
      }

      let left = expression(arguments[0], blocks, expecting: compiler.plain_kind(arguments[1]))
      let right = expression(arguments[1], blocks, expecting: compiler.plain_kind(arguments[0]))
      _ = compiler.range(of: given)
      return .operation(word, [left, right])
   }

   /// A field of a battler given by its word.
   private func battler(_ ref: String, _ subject: String) -> Expression
   {
      return .read(ref: EffectReferences.number(ref),
                   subject: EffectLanguage.BATTLER_SUBJECTS.firstIndex(of: subject) ?? 0, argument: 0)
   }

   private func reference(_ node: JsonObject) -> Expression
   {
      let name = node.text("ref")!
      let subjects = EffectLanguage.BATTLER_SUBJECTS

      guard name != "value" else
      {
         return .value
      }

      let head = String(name.split(separator: ".", omittingEmptySubsequences: false)[0])

      if !subjects.contains(head), !["move", "field", "side"].contains(head), name.contains(".")
      {
         error("point-subject", node, ["name": .string(head)])
         return .number(0)
      }

      if let of = node.text("of"), !subjects.contains(of)
      {
         error("point-subject", node, ["name": .string(of)])
         return .number(0)
      }

      guard let read = compiler.resolve(node) else
      {
         return .number(0)
      }

      switch read.form
      {
         case .has(let kind, let id):
            return .has(kind: kind, subject: read.subject, id: id)

         case .role:
            error("pure", node, ["what": "record roles"])
            return .number(0)

         case .item:
            error("pure", node, ["what": .string("\(EffectReferences.TRANSFORMS_WITH)() (transformation rules)")])
            return .number(0)

         case .field(let argument):
            return .read(ref: EffectReferences.number(read.reference.ref!), subject: read.subject, argument: argument)
      }
   }

   private func call(_ node: JsonObject, _ blocks: [Set<String>], expecting expected: String?) -> Expression
   {
      guard compiler.is_call_right(node) else
      {
         return .number(0)
      }

      let name = node.text("call")!
      let arguments = EffectCompiler.arguments(node)

      if EffectLanguage.RANDOM_FUNCTIONS.contains(name)
      {
         error("pure", node, ["what": .string("\(name)() (it draws)")])
         return .number(0)
      }

      guard name == "is_foe" || name == "is_ally" else
      {
         return .call(name, arguments.map { expression($0, blocks, expecting: expected) })
      }

      if let other = arguments.first(where: { $0.object?.has("subject") != true })
      {
         let shown = (try? EffectFormatter.format_expression(other)) ?? ""
         error("point-subject", node, ["name": .string(shown)])
         return .number(0)
      }

      return .operation(name == "is_foe" ? "!=" : "==", arguments.map { battler("side", $0.object!.text("subject")!) })
   }
}
