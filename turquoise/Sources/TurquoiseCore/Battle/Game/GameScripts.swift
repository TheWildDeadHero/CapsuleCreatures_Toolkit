import Foundation

/// The sources of the game's scripts while they are open for editing, by their full paths.
struct OpenScripts
{
   /// The text of a source, or nil for one that is not open.
   let text: (_ path: String) -> String?

   /// Changes the text of a source as one step of its own history.
   let change: (_ path: String, _ text: String, _ label: String) -> Void
}

/// The game's scripts as the battle data's pages need them: their names for choices, and following a rename.
/// The battle data of a game without scripts simply finds none.
struct GameScripts
{
   /// The kinds of names conditions and records of the battle data may use.
   enum Kind: String, CaseIterable
   {
      case script
      case flag
      case `var`
   }

   private static let SOURCES_KEY = "sources"
   private static let WORLD_KEY = "world"
   private static let BATTLE_KEY = "battle"
   private static let DARKNESS_WORD = "darkness"
   private static let (OPENING, CLOSING): (Set<String>, Set<String>) = (["{", "("], ["}", ")"])

   /// How many tokens after its first word a statement names something: after its kind.
   private static let NAME_OFFSET = 2

   private let project: BattleProject
   private let manifest: JsonObject
   private let folder: String

   /// Reads the scripts manifest of a battle's game; nil when it has none.
   init?(_ project: BattleProject)
   {
      guard let path = project.scripts_manifest(), let manifest = try? JsonText.load(path) else
      {
         return nil
      }

      self.project = project
      self.manifest = manifest
      folder = Files.folder(of: path)
   }

   // -- names --------------------------------------------------------------------------------------------------------

   private var sources: [String] { manifest.array(GameScripts.SOURCES_KEY)?.texts ?? [] }

   private func path(of source: String) -> String { Files.join(folder, source) }

   private func tokens(_ source: String) throws -> [ScriptToken]
   {
      let text = try project.script_text(path(of: source))
      return try ScriptLexer.tokens(text, file: source, keywords: ScriptLanguage.WORDS)
   }

   private static func add_declared(_ tokens: [ScriptToken], to found: inout [Kind: [String]])
   {
      var depth = 0

      for (token, next) in zip(tokens, tokens.dropFirst())
      {
         if token.kind == .symbol
         {
            depth += OPENING.contains(token.text) ? 1 : CLOSING.contains(token.text) ? -1 : 0
         }
         else if depth == 0, next.kind == .name, let kind = Kind(rawValue: token.text),
                 !Kind.allCases.contains(where: { found[$0]!.contains(next.text) })
         {
            found[kind]!.append(next.text)
         }
      }
   }

   /// The names the sources declare, and the variables that come with eggs and calls. A source that does not read is
   /// left out: the script editor reports it.
   var names: [Kind: [String]]
   {
      var found = Dictionary(uniqueKeysWithValues: Kind.allCases.map { ($0, [String]()) })
      sources.compactMap { try? tokens($0) }.forEach { GameScripts.add_declared($0, to: &found) }

      if !manifest[GameScripts.BATTLE_KEY].is_null
      {
         let data = project.merged()

         if data.child(BattleEggs.EGGS_KEY) != nil
         {
            found[.var]!.append(ScriptBattle.Eggs.MEMBER)
         }

         if data.child("calls")?.objects("lists").isEmpty == false
         {
            found[.var]! += [ScriptBattle.Calls.METHOD, ScriptBattle.Calls.CONTACT]
         }
      }

      return found
   }

   /// Every flag and variable that exists, with those of field and step effects, field actions, flight points, the
   /// escape point and the darkness.
   var declared: [Kind: Set<String>]
   {
      typealias Fields = ScriptCompiler.FieldNames
      typealias Steps = ScriptCompiler.StepNames
      var found = names.mapValues(Set.init)
      let world = BattleGameWorld(project)?.world
      let has_battle = !manifest[GameScripts.BATTLE_KEY].is_null

      if has_battle
      {
         found[.var]!.formUnion(FieldEffectEdits.names(project).map(FieldEffectEdits.variable))
         let steps = StepEffectEdits.names(project)
         found[.var]!.formUnion(steps.map(StepEffectEdits.variable))

         if !FieldActionEdits.names(project).isEmpty
         {
            found[.var]!.formUnion([Fields.MEMBER, Fields.ANSWER])
         }

         if !steps.isEmpty
         {
            found[.var]!.formUnion([Steps.MEMBER, Steps.OUTCOME])
         }
      }

      if !manifest[GameScripts.WORLD_KEY].is_null, let world
      {
         found[.flag]!.formUnion(world.flight_points.map { Fields.FLIGHT_FLAG + $0.name })
         found[.var]!.formUnion(world.has_escape ? Fields.ESCAPE : [])
      }

      if world?.is_dark == true || sources.contains(where: {
         (try? tokens($0))?.contains { $0.kind == .name && $0.text == GameScripts.DARKNESS_WORD } == true
      })
      {
         found[.var]!.insert(Fields.DARKNESS)
      }

      return found
   }

   // -- renames ------------------------------------------------------------------------------------------------------

   /// What a statement names, for a rename.
   struct Statement
   {
      /// Its first word, and the words after it that take the name.
      let word: String
      let kinds: [String]

      /// The word right before the name; without one the name follows the kind.
      var mark: String?
   }

   private static let SOURCE_ENDING = ".cscript"

   /// The scripts of the game's folder that name something, with the line of each: "talk.cscript: line 3".
   /// - Parameter skips_comments: whether what follows // does not count.
   static func users(_ project: BattleProject, _ statement: Statement, _ name: String,
                     skips_comments: Bool = false) throws -> [String]
   {
      guard let manifest = project.scripts_manifest() else
      {
         return []
      }

      let folder = Files.folder(of: manifest)
      let kinds = statement.kinds.joined(separator: "|")
      let between = statement.mark.map { "\\b[^;]*\\s\($0)" } ?? ""
      let own_name = NSRegularExpression.escapedPattern(for: name)
      let pattern = "\\b\(statement.word)\\s+(\(kinds))\(between)\\s+\(own_name)\\b"
      let finder = try NSRegularExpression(pattern: pattern)

      return Files.files(under: folder, ending: SOURCE_ENDING).flatMap { path -> [String] in
         guard let source = try? project.script_text(path) else
         {
            return []
         }

         let lines = source.split(separator: "\n", omittingEmptySubsequences: false)

         return lines.enumerated().compactMap { index, line in
            let comment = skips_comments ? line.range(of: "//")?.lowerBound : nil
            let text = String(line[..<(comment ?? line.endIndex)])
            let is_named = finder.firstMatch(in: text, range: NSRange(text.startIndex..., in: text)) != nil
            return is_named ? "\(Files.relative(path, to: folder)): line \(index + 1)" : nil
         }
      }
   }

   private static func name_place(_ tokens: [ScriptToken], _ index: Int, _ statement: Statement) -> Int?
   {
      let place = index + NAME_OFFSET

      guard tokens[index].kind == .name, tokens[index].text == statement.word, place < tokens.count,
            statement.kinds.contains(tokens[index + 1].text) else
      {
         return nil
      }

      guard let mark = statement.mark else
      {
         return place
      }

      let rest = tokens[place..<(tokens.count - 1)].prefix { $0.text != ";" }
      return rest.firstIndex { $0.kind == .name && $0.text == mark }.map { $0 + 1 }
   }

   private func renamed(_ text: String, _ source: String, _ old: String, to new: String,
                        _ places: ([ScriptToken]) -> [Int]) throws -> String
   {
      do
      {
         let tokens = try ScriptLexer.tokens(text, file: source, keywords: ScriptLanguage.WORDS)
         return ScriptUses.replaced(places(tokens).map { tokens[$0] }, old, with: new, in: text)
      }
      catch
      {
         throw DocumentError("fix the syntax error first: \(words(for: error))")
      }
   }

   /// A source with a rename of the battle data followed in its statements and in the names that come with it.
   private func followed(_ text: String, _ source: String, _ statement: Statement?, _ old: String, to new: String,
                         _ implicit: [(old: String, new: String)]) throws -> String
   {
      var made = try renamed(text, source, old, to: new) { tokens in
         guard let statement else
         {
            return []
         }

         let places = tokens.indices.compactMap { GameScripts.name_place(tokens, $0, statement) }
         return places.filter { tokens[$0].text == old }
      }

      for (name, new_name) in implicit
      {
         made = try renamed(made, source, name, to: new_name) { ScriptUses.places(of: name, in: $0) }
      }

      return made
   }

   /// Changes a source that another page has open. What is typed there since stays when the step is undone: the rename
   /// is taken back in the text of then.
   private func change_open(_ path: String, _ open: OpenScripts, _ label: String, _ text: String,
                            undo: @escaping (String) throws -> String, redo: @escaping (String) throws -> String)
   {
      open.change(path, text, label)

      let again = { (change: (String) throws -> String) in
         if let now = open.text(path), let made = try? change(now), made != now
         {
            open.change(path, made, label)
         }
      }
      EditGroup.follow(undo: { again(undo) }, redo: { again(redo) })
   }

   /// Follows a rename in the battle data into the scripts: the statements that name it, and the names that come with
   /// it (a field effect's variable). The changes belong to the undo step open now and are saved with the battle data.
   /// - Returns: the changed sources with how many of their lines changed.
   static func follow(_ project: BattleProject, _ statement: Statement?, _ old: String, to new: String,
                      implicit: [(old: String, new: String)] = [], label: String) throws -> [String]
   {
      guard old != new, let scripts = GameScripts(project) else
      {
         return []
      }

      var found: [String] = []

      for source in scripts.sources
      {
         let path = scripts.path(of: source)

         guard let before = try? project.script_text(path) else
         {
            continue
         }

         let rename = { try scripts.followed($0, source, statement, old, to: new, implicit) }
         let text = try rename(before)

         if text != before
         {
            if let open = project.open_scripts, open.text(path) != nil
            {
               let back = implicit.map { (old: $0.new, new: $0.old) }
               scripts.change_open(path, open, label, text,
                                   undo: { try scripts.followed($0, source, statement, new, to: old, back) },
                                   redo: rename)
            }
            else
            {
               try EffectSource.write(project.script_source(path), text, label)
            }

            let lines = [before, text].map { $0.split(separator: "\n", omittingEmptySubsequences: false) }
            found.append("scripts: \(source) (\(zip(lines[0], lines[1]).filter { $0 != $1 }.count))")
         }
      }

      return found
   }
}
