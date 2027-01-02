/// What an expression at one place may name, for completion, colours and checks.
public struct ExpressionNames
{
   /// Formula inputs, pipeline inputs and variables, record roles, `species.NAME`.
   public var inputs: [String]
   public var constants: [String]

   /// What it may call, with the number of arguments.
   public var functions: OrderedMap<String, Int>

   public init(inputs: [String] = [], constants: [String] = [], functions: OrderedMap<String, Int> = OrderedMap())
   {
      self.inputs = inputs
      self.constants = constants
      self.functions = functions
   }

   // -- the language -------------------------------------------------------------------------------------------------

   /// Every operator level, loosest first; the operators before one value bind tightest.
   public static let PRECEDENCE = RulesetLanguage.LEVELS + [RulesetLanguage.UNARY_OPERATORS]

   /// The operator levels as one line, for tool tips.
   public static let PRECEDENCE_TEXT = PRECEDENCE.map { (level: [String]) in
      level.joined(separator: " ")
   }.joined(separator: " ; ")

   public static let BIT_OPERATORS = ["&", "|", "^", "<<", ">>", "~"]
   private static let CHECK_PLACE = "expression"

   /// Why a name is refused as an input or a formula's argument, or nil.
   public static func input_problem(_ name: String) -> String?
   {
      return RulesetLanguage.is_input_name(name) ? nil
             : "input \(JsonText.repr(name)): must be an identifier (letters, digits, _)"
   }

   // -- the names of a place -----------------------------------------------------------------------------------------

   /// The ruleset's own constants.
   public static func ruleset_constants(_ project: BattleProject) -> [String]
   {
      return project.ruleset.data.child("constants")?.keys ?? []
   }

   /// What a ruleset formula may name.
   public static func of_formula(_ project: BattleProject, _ slot: String) -> ExpressionNames
   {
      return ExpressionNames(inputs: RulesetFormulas.inputs(project, slot).map(\.name),
                             constants: ruleset_constants(project), functions: RulesetLanguage.FUNCTIONS)
   }

   /// What a pipeline's step may name.
   /// - Parameter before: Only the variables of the steps before this one; nil takes every step's.
   public static func of_pipeline(_ project: BattleProject, _ pipeline: String,
                                  before: Int? = nil) throws -> ExpressionNames
   {
      var inputs = try PipelineEdits.inputs(pipeline)
      let steps = try PipelineEdits.shown_steps(project, pipeline)

      for step in steps.prefix(before ?? steps.count)
      {
         for variable in ["let", "roll"].compactMap({ step.object?.text($0) }) where !inputs.contains(variable)
         {
            inputs.append(variable)
         }
      }

      let language = Array(RulesetLanguage.FUNCTIONS.entries) + Array(RulesetLanguage.HELPERS.entries)
      let named = RulesetFormulas.named(project).map
      {
         ($0, RulesetFormulas.formula(project, $0).array("args")?.count ?? 0)
      }

      return ExpressionNames(inputs: inputs, constants: ruleset_constants(project) + RulesetLanguage.BATTLE_CONSTANTS,
                             functions: OrderedMap(language + named))
   }

   /// What an expression field completes.
   public var completion_words: [String]
   {
      var seen: Set<String> = []
      return (inputs + constants + functions.keys).filter { seen.insert($0).inserted }
   }

   // -- reading an expression ----------------------------------------------------------------------------------------

   /// What a piece of an expression is.
   public enum Kind: String
   {
      case number, input, species_field, constant, function, bit_operator, `operator`, unknown, invalid
   }

   /// A piece of an expression; the places count Unicode scalars.
   public struct Span: Equatable
   {
      public let start: Int
      public let end: Int
      public let kind: Kind
   }

   private static func kind(_ name: String, is_call: Bool, _ names: ExpressionNames?) -> Kind
   {
      if is_call
      {
         return names?.functions.contains(name) != false ? .function : .unknown
      }

      let input: Kind = name.hasPrefix(BattleProgression.SPECIES_PREFIX) ? .species_field : .input

      guard let names, !names.inputs.contains(name) else
      {
         return input
      }

      return names.constants.contains(name) ? .constant : .unknown
   }

   /// An expression cut into its pieces, without spaces.
   /// - Parameter names: What its place knows; nil checks no names.
   public static func spans(_ text: String, _ names: ExpressionNames? = nil) -> [Span]
   {
      let scalars = Array(text.unicodeScalars)
      var found: [Span] = []
      var at = 0

      while at < scalars.count
      {
         guard let start = scalars[at...].firstIndex(where: { !$0.properties.isWhitespace }) else
         {
            // Spaces at the end are no piece; a line break after the last of them is.
            let last = scalars[at...].lastIndex { $0 != "\n" }
            at = last.map { $0 + 1 } ?? at
            return at < scalars.count ? found + [Span(start: at, end: scalars.count, kind: .invalid)] : found
         }

         let (word, end) = ExpressionParser.word(in: scalars, at: start)
         let kind: Kind

         switch word
         {
            case .number:
               kind = .number

            case .name(let name):
               let next = scalars[end...].first { !$0.properties.isWhitespace }
               kind = self.kind(name, is_call: next == "(", names)

            case .mark(let mark):
               kind = !ExpressionParser.is_mark(mark) ? .invalid
                      : BIT_OPERATORS.contains(mark) ? .bit_operator : .operator
         }

         found.append(Span(start: start, end: end, kind: kind))
         at = end
      }

      return found
   }

   /// Why an expression cannot be read with these names, or nil. What its results can reach is checked when the data
   /// compiles.
   public func problem(_ text: String) -> String?
   {
      let constants = Set(constants)

      do
      {
         _ = try ExpressionParser.parse(.string(text), inputs, constants.contains, ExpressionNames.CHECK_PLACE,
                                        functions: Dictionary(uniqueKeysWithValues: Array(functions.entries)))
         return nil
      }
      catch
      {
         return TurquoiseCore.words(for: error)
      }
   }

   private static func piece(_ text: String, _ span: Span) -> String
   {
      return String(String.UnicodeScalarView(Array(text.unicodeScalars)[span.start..<span.end]))
   }

   /// The names an expression uses that its place does not know.
   public func unknown_names(_ text: String) -> [String]
   {
      var seen: Set<String> = []
      return ExpressionNames.spans(text, self).filter { $0.kind == .unknown }.map { ExpressionNames.piece(text, $0) }
         .filter { seen.insert($0).inserted }
   }

   /// The pieces of an expression of some kinds.
   public static func words(_ text: String, of kinds: Set<Kind>) -> [String]
   {
      return spans(text).filter { kinds.contains($0.kind) }.map { piece(text, $0) }
   }
}
