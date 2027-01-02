/// The words of the script language for the editor: which fit at a place, and what they are for.
public struct ScriptWords
{
   /// The declared names completion offers, by kind.
   public typealias Names = [ScriptOutline.Kind: [String]]

   /// Example statements to insert, by first word.
   public static let TEMPLATES: [(word: String, text: String)] =
      [("lock", "lock all;"), ("release", "release all;"), ("wait_msg", "wait_msg;"), ("wait_state", "wait_state;"),
       ("remove", "remove 1;"), ("visible", "visible 1 off;"), ("set_template", "set_template 1 pos 3 4;"),
       ("door", "door open 1 2;"), ("weather", "weather set 3;"), ("fade", "fade to_black speed 2;"),
       ("set_metatile", "set_metatile 1 2 5 1;"), ("respawn", "respawn 1;"), ("set_warp", "set_warp dynamic town 1 2;"),
       ("sound", "sound se 9;"), ("wait_sound", "wait_sound se;"), ("mart", "mart shop_list;"),
       ("msg", "msg \"Hello\" nowait;"), ("msgbox", "msgbox npc \"Hello\";"), ("call", "call other loose;"),
       ("warp", "warp town 1 2 nowait;"), ("wait_moves", "wait_moves last;"), ("route", "route 1 walk_up nowait;"),
       ("override", "override apply SET_NAME;"), ("face", "face selected opposite_player;")]

   /// Words that follow certain statements.
   private static let MODIFIERS: [(word: String, statements: [String])] =
      [("all", ["lock", "release"]), ("on", ["visible"]), ("off", ["visible"]), ("speed", ["fade"]), ("swap", ["fade"]),
       ("repeat", ["route"]), ("skip", ["route"]), ("nowait", ["route"])]

   /// Keywords that start no statement.
   private static let NO_STATEMENTS: Set =
      ["flag", "var", "const", "native", "script", "map_scripts", "of", "else", "case", "default", "not", "game",
       "cancel", "waits", "value", "yes", "no", "true", "false", "self", "player"]
   private static let FIELD_WORDS = ["field_effect", "field_action", "flight", "darkness", "escape"]
   private static let DECLARATIONS = ["flag", "var", "const", "native", "script", "map_scripts", "when", "movement",
                                      "mart", "step"]
   private static let OBJECT_WORDS = ["camera", "last", "selected", "encounter"]
   private static let OBJECT_STATEMENTS: Set = ["move", "face", "hide", "show", "route", "wait_moves", "place",
                                                "remove", "visible", "set_template"]
   private static let TYPES = ["u8", "u16", "u32"]

   /// Words of a statement before its second operand.
   private static let SECOND_OPERAND = 2

   private let language: ScriptLanguage
   private let kinds: [String: [String]]
   private let statements: [String]

   public init(_ language: ScriptLanguage)
   {
      self.language = language
      kinds = ScriptWords.kinds(of: language)
      let reserved = ScriptWords.NO_STATEMENTS.union(language.lifetimes).union(ScriptWords.TYPES)
      statements = ScriptWords.unique(language.keywords.subtracting(reserved).sorted() +
                                      ScriptLanguage.FIELD_STATEMENTS + ScriptWords.FIELD_WORDS)
   }

   /// Every word of the language.
   public var keywords: Set<String>
   {
      let routes = RouteWords.STEPS.flatMap { [$0.word] + $0.arguments }
      let all = [Array(language.keywords), statements, ScriptWords.DECLARATIONS, language.triggers,
                 Array(kinds.values.joined()), routes, ScriptWords.OBJECT_WORDS, language.lifetimes, ["glitch"]].joined()

      // Kinds of two words are no words to color.
      return Set(all.filter { !$0.contains(" ") })
   }

   private static func unique(_ words: [String]) -> [String]
   {
      var seen: Set<String> = []
      return words.filter { seen.insert($0).inserted }
   }

   /// The words each statement takes after its first one, or after its object.
   private static func kinds(of language: ScriptLanguage) -> [String: [String]]
   {
      let words = language.machine.words
      var kinds = ["door": words("DoorOp"), "weather": words("WeatherOp"), "fade": words("FadeOp"),
                   "set_warp": language.warp_slots, "sound": language.sounds.map(\.word),
                   "wait_sound": words("SoundWait"), "set_template": words("TemplateOp"),
                   "msgbox": ScriptLanguage.MESSAGE_BOXES, "msg": ["nowait", "instant", "autoscroll"],
                   "warp": language.transitions + ["nowait"], "override": ["apply", "clear"],
                   "face": ScriptLanguage.DIRECTIONS + ScriptLanguage.FACES, "call": ["loose"]]

      for (word, statements) in MODIFIERS
      {
         statements.forEach { kinds[$0, default: []].append(word) }
      }

      kinds["field_effect"] = words("FieldEffectOp")
      kinds["field_action"] = words("FieldActionOp")
      kinds["flight"] = words("FlightOp")
      return kinds.mapValues(unique)
   }

   // -- completion ---------------------------------------------------------------------------------------------------

   /// The words that may come at the end of a text, the source before the cursor.
   public func completions(_ text: String, _ names: Names) -> [String]
   {
      let place = ScriptPlace(text)

      guard !place.is_in_comment else
      {
         return []
      }

      return ScriptWords.unique(candidates(place, names)).filter { $0.hasPrefix(place.partial) && $0 != place.partial }
   }

   /// The help of a word: that of a route's steps.
   public func help(_ word: String, after text: String) -> String?
   {
      return ScriptPlace(text).block == .route ? RouteWords.step(word)?.help : nil
   }

   private func candidates(_ place: ScriptPlace, _ names: Names) -> [String]
   {
      let words = place.words
      let constants = names[.constant] ?? []

      switch place.block
      {
         case .top:
            guard let first = words.first else
            {
               return ScriptWords.DECLARATIONS
            }

            return first == "when" ? ["not", "game", "glitch"] : declaration(words)

         case .mart:
            return constants

         case .map_scripts:
            guard let first = words.first else
            {
               return language.triggers
            }

            if words.last == "->"
            {
               return names[.script] ?? []
            }

            return ScriptLanguage.CONDITION_TRIGGERS.contains(first) ? ["flag", "var", "->"] + constants : ["->"]

         case .route:
            guard let first = words.first else
            {
               return RouteWords.WORDS
            }

            switch first
            {
               case "set", "clear":
                  return names[.flag] ?? []

               case "step":
                  return names[.step] ?? []

               default:
                  return words.count == 1 ? RouteWords.step(first)?.arguments ?? [] : []
            }

         case .script:
            return statement(words, names, constants)
      }
   }

   /// The words after a flag's or variable's name.
   private func declaration(_ words: [String]) -> [String]
   {
      guard words[0] == "flag" || words[0] == "var", let last = words.last,
            words.count >= ScriptWords.SECOND_OPERAND else
      {
         return []
      }

      if words.count == ScriptWords.SECOND_OPERAND
      {
         return [":"]
      }

      if words[0] == "var", last == ":"
      {
         return ScriptWords.TYPES
      }

      return last == ":" || words[0] == "var" && ScriptWords.TYPES.contains(last) ? language.lifetimes : []
   }

   private func statement(_ words: [String], _ names: Names, _ constants: [String]) -> [String]
   {
      guard let first = words.first else
      {
         return statements + ScriptWords.TEMPLATES.map(\.word)
      }

      let is_first_operand = words.count == 1
      let is_second_operand = words.count == ScriptWords.SECOND_OPERAND

      if first == "call" || first == "goto"
      {
         return is_first_operand ? names[.script] ?? [] : kinds[first] ?? []
      }

      if words.last == "(", words.count >= ScriptWords.SECOND_OPERAND
      {
         let kind = ["flag": ScriptOutline.Kind.flag, "var": .variable, "script": .script]
         return kind[words[words.count - ScriptWords.SECOND_OPERAND]].flatMap { names[$0] } ?? []
      }

      switch first
      {
         case "override":
            return is_first_operand ? kinds[first] ?? [] : is_second_operand ? names[.override_set] ?? [] : []

         case "mart" where is_first_operand:
            return names[.mart] ?? []

         case _ where is_first_operand && ScriptWords.OBJECT_STATEMENTS.contains(first):
            return ["self", "player"] + ScriptWords.OBJECT_WORDS + constants

         case "route" where is_second_operand:
            return ["{"] + (names[.movement] ?? [])

         case "set_warp" where is_second_operand, "warp" where is_first_operand:
            return names[.map] ?? []

         case "if", "while", "set", "clear":
            return ["flag", "var"] + constants

         default:
            return (kinds[first] ?? []) + constants
      }
   }
}

/// Where the end of a text is: its block, and the words of its statement so far.
struct ScriptPlace
{
   enum Block
   {
      case top, script, route, map_scripts, mart
   }

   private static let OPERATORS: Set = ["->", "==", "!=", "<=", ">=", "&&", "||", "+=", "-="]
   private static let OPERATOR_LENGTH = 2

   let block: Block
   let words: [String]

   /// The word being typed.
   let partial: String

   /// Whether the text ends inside a comment.
   let is_in_comment: Bool

   init(_ text: String)
   {
      let characters = Array(text.unicodeScalars)
      let part = { (from: Int, to: Int) in String(String.UnicodeScalarView(characters[from..<to])) }
      var blocks: [Block] = []
      var words: [String] = []
      var at = 0
      var ends_with_word = false
      var in_comment = false

      while at < characters.count
      {
         let start = at
         let next = characters[at]
         let pair = part(at, min(at + ScriptPlace.OPERATOR_LENGTH, characters.count))
         ends_with_word = false
         in_comment = false

         if pair == "//" || pair == "/*"
         {
            let is_line = pair == "//"
            at = ScriptPlace.end_of_comment(characters, at, is_line: is_line)
            in_comment = at == characters.count && (is_line || !ScriptPlace.closes(characters, from: start))
         }
         else if next == "\""
         {
            at = ScriptPlace.end_of_text(characters, at)
            words.append("\"\"")
         }
         else if ScriptPlace.is_word_part(next)
         {
            while at < characters.count, ScriptPlace.is_word_part(characters[at])
            {
               at += 1
            }

            words.append(part(start, at))
            ends_with_word = at == characters.count && !("0"..."9").contains(next)
         }
         else if ScriptPlace.OPERATORS.contains(pair)
         {
            words.append(pair)
            at += ScriptPlace.OPERATOR_LENGTH
         }
         else
         {
            switch next
            {
               case "{":
                  blocks.append(ScriptPlace.opened(by: words, in: blocks.last ?? .top))
                  words = []

               case "}":
                  _ = blocks.popLast()
                  words = []

               case ";":
                  words = []

               default:
                  words += next.properties.isWhitespace ? [] : [String(next)]
            }

            at += 1
         }
      }

      partial = ends_with_word ? words.removeLast() : ""
      self.words = words
      is_in_comment = in_comment
      block = blocks.last ?? .top
   }

   private static func is_word_part(_ character: Unicode.Scalar) -> Bool
   {
      return character == "_" || character.isASCII && (character.properties.isAlphabetic ||
                                                       character.properties.numericType != nil)
   }

   private static func end_of_comment(_ characters: [Unicode.Scalar], _ start: Int, is_line: Bool) -> Int
   {
      var at = start + OPERATOR_LENGTH

      while at < characters.count
      {
         if is_line && characters[at] == "\n"
         {
            return at
         }

         if !is_line && characters[at] == "*" && at + 1 < characters.count && characters[at + 1] == "/"
         {
            return at + OPERATOR_LENGTH
         }

         at += 1
      }

      return characters.count
   }

   /// Whether the characters, a comment in full, end with its closing mark.
   private static func closes(_ characters: [Unicode.Scalar], from start: Int) -> Bool
   {
      let marks = OPERATOR_LENGTH * 2
      return characters.count - start >= marks && characters.suffix(OPERATOR_LENGTH).elementsEqual(["*", "/"])
   }

   private static func end_of_text(_ characters: [Unicode.Scalar], _ start: Int) -> Int
   {
      var at = start + 1

      while at < characters.count, characters[at] != "\""
      {
         // A backslash takes the next character with it.
         at += characters[at] == "\\" ? 2 : 1
      }

      return min(at + 1, characters.count)
   }

   /// The kind of the block that opens after some words.
   private static func opened(by words: [String], in outer: Block) -> Block
   {
      if words.first == "route" || outer == .top && words.first == "movement"
      {
         return .route
      }

      guard outer == .top else
      {
         return outer
      }

      return ["map_scripts": .map_scripts, "mart": .mart, "script": .script][words.first ?? ""] ?? .top
   }
}
