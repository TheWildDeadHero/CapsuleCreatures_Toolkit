/// A part of a parsed expression.
public indirect enum ExpressionNode: Equatable
{
   case number(Int)

   /// A number too large to compute with, as its digits.
   case huge(String)

   case variable(String)
   case constant(String)

   /// An operator before its operand: "-", "!" or "~".
   case unary(String, ExpressionNode)

   case binary(String, ExpressionNode, ExpressionNode)
   case call(String, [ExpressionNode])

   /// The variables it reads.
   public var used_inputs: Set<String>
   {
      switch self
      {
         case .number, .huge, .constant:
            return []

         case .variable(let name):
            return [name]

         case .unary(_, let operand):
            return operand.used_inputs

         case .binary(_, let left, let right):
            return left.used_inputs.union(right.used_inputs)

         case .call(_, let arguments):
            return arguments.reduce(into: []) { $0.formUnion($1.used_inputs) }
      }
   }

   /// Whether it calls a function by this name.
   public func calls(_ name: String) -> Bool
   {
      switch self
      {
         case .number, .huge, .constant, .variable:
            return false

         case .unary(_, let operand):
            return operand.calls(name)

         case .binary(_, let left, let right):
            return left.calls(name) || right.calls(name)

         case .call(let called, let arguments):
            return called == name || arguments.contains { $0.calls(name) }
      }
   }
}

/// A word of an expression.
public enum ExpressionToken: Equatable
{
   case number(String)
   case name(String)
   case mark(String)

   /// The word as a message shows it.
   var words: String
   {
      switch self
      {
         case .number(let digits):
            let shown = digits.drop { $0 == "0" }
            return shown.isEmpty ? "0" : String(shown)

         case .name(let text), .mark(let text):
            return JsonText.repr(text)
      }
   }
}

/// Reads expressions of the ruleset language into trees.
public struct ExpressionParser
{
   private static let LONG_MARKS: Set = ["<<", ">>", "<=", ">=", "==", "!=", "&&", "||"]
   private static let MARKS: Set<Unicode.Scalar> = Set("+-*/%()<>!,&|^~".unicodeScalars)
   private static let LONG_MARK_LENGTH = 2

   private let tokens: [ExpressionToken]
   private var position = 0
   private let names: Set<String>
   private let is_constant: (String) -> Bool
   private let functions: [String: Int]
   private let where_: String

   /// Parses an expression.
   /// - Parameters:
   ///   - text: The expression, which must be text.
   ///   - names: The inputs it may read.
   ///   - is_constant: Whether a name is a constant.
   ///   - functions: Functions besides the language's own, with their argument counts.
   public static func parse(_ text: Json, _ names: some Sequence<String>, _ is_constant: @escaping (String) -> Bool,
                            _ where_: String, functions: [String: Int] = [:]) throws -> ExpressionNode
   {
      guard let written = text.text, !written.is_blank else
      {
         throw RulesetError("\(where_): expression must be a non-empty string")
      }

      let own = Dictionary(uniqueKeysWithValues: Array(RulesetLanguage.FUNCTIONS.entries))
      var parser = ExpressionParser(tokens: try tokenize(written, where_), names: Set(names),
                                    is_constant: is_constant,
                                    functions: own.merging(functions) { $1 }, where_: where_)
      return try parser.read_whole()
   }

   private init(tokens: [ExpressionToken], names: Set<String>, is_constant: @escaping (String) -> Bool,
                functions: [String: Int], where_: String)
   {
      self.tokens = tokens
      self.names = names
      self.is_constant = is_constant
      self.functions = functions
      self.where_ = where_
   }

   // -- words --------------------------------------------------------------------------------------------------------

   /// Splits an expression into words.
   public static func tokenize(_ text: String, _ where_: String) throws -> [ExpressionToken]
   {
      let scalars = Array(text.unicodeScalars)
      var found: [ExpressionToken] = []
      var at = 0

      while at < scalars.count
      {
         guard !scalars[at].properties.isWhitespace else
         {
            at += 1
            continue
         }

         let (word, end) = word(in: scalars, at: at)

         if case .mark(let mark) = word, !is_mark(mark)
         {
            throw RulesetError("\(where_): character \(JsonText.repr(mark)) is not allowed")
         }

         found.append(word)
         at = end
      }

      return found
   }

   /// The word that starts at a place, and where it ends. Any other character comes back as a mark.
   static func word(in scalars: [Unicode.Scalar], at start: Int) -> (word: ExpressionToken, end: Int)
   {
      if is_digit(scalars[start])
      {
         let end = end(of: scalars, from: start, while: is_digit)
         return (.number(slice(scalars, start, end)), end)
      }

      if is_letter(scalars[start])
      {
         let end = end_of_name(scalars, from: start)
         return (.name(slice(scalars, start, end)), end)
      }

      let pair = slice(scalars, start, min(start + LONG_MARK_LENGTH, scalars.count))
      let end = start + (LONG_MARKS.contains(pair) ? LONG_MARK_LENGTH : 1)
      return (.mark(slice(scalars, start, end)), end)
   }

   /// Whether the language has an operator or other mark.
   static func is_mark(_ mark: String) -> Bool
   {
      return LONG_MARKS.contains(mark) || mark.unicodeScalars.allSatisfy(MARKS.contains)
   }

   private static func is_digit(_ scalar: Unicode.Scalar) -> Bool { ("0"..."9").contains(scalar) }

   private static func is_letter(_ scalar: Unicode.Scalar) -> Bool
   {
      return ("a"..."z").contains(scalar) || ("A"..."Z").contains(scalar) || scalar == "_"
   }

   private static func is_name_part(_ scalar: Unicode.Scalar) -> Bool { is_letter(scalar) || is_digit(scalar) }

   private static func slice(_ scalars: [Unicode.Scalar], _ start: Int, _ end: Int) -> String
   {
      return String(String.UnicodeScalarView(scalars[start..<end]))
   }

   private static func end(of scalars: [Unicode.Scalar], from start: Int,
                           while belongs: (Unicode.Scalar) -> Bool) -> Int
   {
      return scalars[start...].firstIndex { !belongs($0) } ?? scalars.count
   }

   /// A name may have parts after dots; a later part may be a number (a.marks.0).
   private static func end_of_name(_ scalars: [Unicode.Scalar], from start: Int) -> Int
   {
      var at = end(of: scalars, from: start, while: is_name_part)

      while at + 1 < scalars.count, scalars[at] == ".", is_name_part(scalars[at + 1])
      {
         at = end(of: scalars, from: at + 1, while: is_digit(scalars[at + 1]) ? is_digit : is_name_part)
      }

      return at
   }

   // -- parsing ------------------------------------------------------------------------------------------------------

   private var next: ExpressionToken? { position < tokens.count ? tokens[position] : nil }

   private mutating func take(_ mark: String) throws
   {
      guard next == .mark(mark) else
      {
         throw RulesetError("\(where_): expected \(mark)" + (next.map { ", got \($0.words)" } ?? " at the end"))
      }

      position += 1
   }

   private mutating func read_whole() throws -> ExpressionNode
   {
      let node = try read_binary(level: 0)

      if let rest = next
      {
         throw RulesetError("\(where_): unexpected \(rest.words)")
      }

      return node
   }

   private mutating func read_binary(level: Int) throws -> ExpressionNode
   {
      guard level < RulesetLanguage.LEVELS.count else
      {
         return try read_unary()
      }

      var node = try read_binary(level: level + 1)

      while case .mark(let mark) = next, RulesetLanguage.LEVELS[level].contains(mark)
      {
         position += 1
         node = .binary(mark, node, try read_binary(level: level + 1))
      }

      return node
   }

   private mutating func read_unary() throws -> ExpressionNode
   {
      if case .mark(let mark) = next, RulesetLanguage.UNARY_OPERATORS.contains(mark)
      {
         position += 1
         return .unary(mark, try read_unary())
      }

      return try read_atom()
   }

   private mutating func read_atom() throws -> ExpressionNode
   {
      guard let token = next else
      {
         throw RulesetError("\(where_): expected a value at the end")
      }

      position += 1

      switch token
      {
         case .number(let digits):
            return Int(digits).map(ExpressionNode.number) ?? .huge(token.words)

         case .mark("("):
            let node = try read_binary(level: 0)
            try take(")")
            return node

         case .mark:
            throw RulesetError("\(where_): unexpected \(token.words)")

         case .name(let name):
            return next == .mark("(") ? try read_call(name) : try read_name(name)
      }
   }

   private mutating func read_call(_ name: String) throws -> ExpressionNode
   {
      guard let count = functions[name] else
      {
         throw RulesetError("\(where_): unknown function \(JsonText.repr(name))")
      }

      var arguments: [ExpressionNode] = []

      repeat
      {
         position += 1
         arguments.append(try read_binary(level: 0))
      }
      while next == .mark(",")

      try take(")")

      guard arguments.count == count else
      {
         throw RulesetError("\(where_): \(name)() takes \(count) argument(s)")
      }

      return .call(name, arguments)
   }

   private func read_name(_ name: String) throws -> ExpressionNode
   {
      if names.contains(name)
      {
         return .variable(name)
      }

      if is_constant(name)
      {
         return .constant(name)
      }

      throw RulesetError("\(where_): unknown name \(JsonText.repr(name)) (inputs: " +
                         "\(names.sorted().joined(separator: ", ")))")
   }
}
