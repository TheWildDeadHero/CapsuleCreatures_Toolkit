import Foundation

/// A scripts manifest and its sources while they are edited, with one undo history for all of them.
public final class ScriptProject
{
   /// Everything an edit can change.
   private struct State
   {
      var manifest: JsonObject
      var texts: [String: String]
   }

   private struct Step
   {
      let label: String
      let state: State
   }

   private static let HISTORY_LIMIT = 200
   private static let SOURCE_ENDING = ".cscript"
   private static let NEW_STACK_DEPTH = 20

   /// The full path of the manifest.
   public let path: String

   /// The manifest and the sources' texts by their paths in it. A source that can't be read has no text.
   public private(set) var manifest: JsonObject
   public private(set) var texts: [String: String]

   /// Sources on the disk that are no UTF-8 text: they are never written.
   public let unreadable: Set<String>

   /// The manifest and the texts as they are on the disk.
   private var saved_manifest: String
   private var saved_texts: [String: String]

   private var undo_steps: [Step] = []
   private var redo_steps: [Step] = []

   /// The source being typed in: further typing there joins the last step.
   private var typed_source: String?

   private init(path: String, manifest: JsonObject, texts: [String: String], unreadable: Set<String>)
   {
      self.path = path
      self.manifest = manifest
      self.texts = texts
      self.unreadable = unreadable
      saved_manifest = PlainJson.format(.object(manifest))
      saved_texts = texts
   }

   // -- files --------------------------------------------------------------------------------------------------------

   /// Opens a manifest and its sources.
   public static func open(_ file: String) throws -> ScriptProject
   {
      let path = Files.full_path(file)
      let manifest = try JsonText.load(path)

      guard manifest.text("schema") == ScriptSettings.SCHEMA else
      {
         throw DocumentError("\(Files.name(of: path)) is not a scripts manifest (schema \(ScriptSettings.SCHEMA))")
      }

      var texts: [String: String] = [:]
      var unreadable: Set<String> = []

      for source in manifest.texts("sources")
      {
         let place = Files.join(Files.folder(of: path), source)

         guard Files.exists(place) else
         {
            continue
         }

         if let bytes = try? Files.read(place), let text = String(validatingUTF8: bytes.map(CChar.init(bitPattern:)) + [0]),
            text.utf8.count == bytes.count
         {
            texts[source] = text
         }
         else
         {
            unreadable.insert(source)
         }
      }

      return ScriptProject(path: path, manifest: manifest, texts: texts, unreadable: unreadable)
   }

   /// Writes a new manifest with one source, and opens it.
   public static func create(_ file: String, source name: String = "main") throws -> ScriptProject
   {
      let path = Files.full_path(file)

      guard !Files.exists(path) else
      {
         throw DocumentError("\(path) exists already")
      }

      let source = name + SOURCE_ENDING
      let place = Files.join(Files.folder(of: path), source)

      if !Files.exists(place)
      {
         try Files.write(place, Array(first_source(name).utf8))
      }

      let manifest = JsonObject([("schema", .string(ScriptSettings.SCHEMA)), ("sources", [.string(source)]),
                                 ("stack_depth", .int(NEW_STACK_DEPTH))])
      try Files.write(path, Array((PlainJson.format(.object(manifest)) + "\n").utf8))
      return try open(path)
   }

   private static func title(_ name: String) -> String { "// \(name): scripts, flags and variables.\n" }

   private static func first_source(_ name: String) -> String
   {
      return title(name) + """

         flag example_seen;

         script example {
             if !flag(example_seen) {
                 msgbox "Hello!";
                 set flag(example_seen);
             }
             close_msg;
         }

         """
   }

   /// The sources' paths, in the manifest's order.
   public var sources: [String] { manifest.texts("sources") }

   /// Whether a source has changes that are not saved.
   public func is_changed(_ source: String) -> Bool { texts[source] != saved_texts[source] }

   private var is_manifest_changed: Bool { PlainJson.format(.object(manifest)) != saved_manifest }

   /// Whether anything is not saved.
   public var dirty: Bool { sources.contains(where: is_changed) || is_manifest_changed }

   /// Saves every changed source, then the manifest that names them.
   public func save() throws
   {
      for source in sources where is_changed(source)
      {
         try save(source)
      }

      if is_manifest_changed
      {
         let text = PlainJson.format(.object(manifest))
         try Files.write(path, Array((text + "\n").utf8))
         saved_manifest = text
      }
   }

   /// Saves one source.
   public func save(_ source: String) throws
   {
      if let text = texts[source]
      {
         try Files.write(Files.join(Files.folder(of: path), source), Array(text.utf8))
         saved_texts[source] = text
      }
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   private var state: State { State(manifest: manifest.copy(), texts: texts) }

   private func restore(_ state: State)
   {
      manifest = state.manifest
      texts = state.texts
   }

   /// The label of the step undo() takes back, or nil.
   public var undo_label: String? { undo_steps.last?.label }

   /// The label of the step redo() applies again, or nil.
   public var redo_label: String? { redo_steps.last?.label }

   /// Groups changes into one undo step. When they throw, everything is put back.
   func edit<Result>(_ label: String, _ change: () throws -> Result) throws -> Result
   {
      let before = state

      do
      {
         let result = try change()

         // Compared as text: a move changes only the order of the keys.
         if before.texts != texts || PlainJson.format(.object(before.manifest)) != PlainJson.format(.object(manifest))
         {
            note(Step(label: label, state: before))
         }

         return result
      }
      catch
      {
         restore(before)
         throw error
      }
   }

   private func note(_ step: Step)
   {
      typed_source = nil
      redo_steps = []
      undo_steps.append(step)
      undo_steps.removeFirst(max(0, undo_steps.count - ScriptProject.HISTORY_LIMIT))
   }

   /// Takes the last step back.
   public func undo() { take(from: &undo_steps, to: &redo_steps) }

   /// Applies the last step taken back again.
   public func redo() { take(from: &redo_steps, to: &undo_steps) }

   private func take(from steps: inout [Step], to others: inout [Step])
   {
      if let step = steps.popLast()
      {
         others.append(Step(label: step.label, state: state))
         restore(step.state)
         typed_source = nil
      }
   }

   /// Takes a source's text as typed. Typing in one source is one step until `end_typing()`.
   public func type(_ text: String, in source: String)
   {
      guard text != texts[source], !unreadable.contains(source) else
      {
         return
      }

      if typed_source != source
      {
         note(Step(label: "typing in \(Files.name(of: source))", state: state))
         typed_source = source
      }

      texts[source] = text
   }

   /// Ends the step of the typing so far.
   public func end_typing() { typed_source = nil }

   /// Changes a setting of the manifest; nil removes it.
   public func set(_ key: String, _ value: Json?, _ label: String) throws
   {
      try edit(label)
      {
         if let value
         {
            manifest[key] = value
         }
         else
         {
            manifest.remove(key)
         }
      }
   }

   /// Adds a source, a file on the disk or a new one. A new one is written when the project is saved.
   public func add_source(_ source: String) throws
   {
      guard source.hasSuffix(ScriptProject.SOURCE_ENDING) else
      {
         throw DocumentError("script sources end in \(ScriptProject.SOURCE_ENDING)")
      }

      guard !sources.contains(source) else
      {
         throw DocumentError("\(source) is a source already")
      }

      let place = Files.join(Files.folder(of: path), source)
      var text: String?

      if Files.exists(place)
      {
         text = try String(contentsOfFile: place, encoding: .utf8)
         saved_texts[source] = text
      }

      try edit("add source")
      {
         manifest.array_or_new("sources").append(.string(source))
         texts[source] = text ??
            ScriptProject.title(String(Files.name(of: source).dropLast(ScriptProject.SOURCE_ENDING.count)))
      }
   }

   /// Takes a source out of the manifest. Its file stays.
   public func remove_source(_ source: String) throws
   {
      try edit("remove source")
      {
         manifest["sources"] = .strings(sources.filter { $0 != source })
         texts[source] = nil
      }
   }

   // -- declarations -------------------------------------------------------------------------------------------------

   /// A flag or variable to declare.
   public struct Declaration
   {
      public var is_variable = false
      public var name = ""
      public var source = ""
      public var lifetime = ""
      public var type = "u8"

      /// The range, or nil for the type's own.
      public var range: (lowest: Int, highest: Int)?

      public init() {}
   }

   /// Whether a text can name something new.
   private static func is_free_name(_ text: String, _ language: ScriptLanguage) -> Bool
   {
      let is_letter = { (c: Unicode.Scalar) in c == "_" || c.isASCII && c.properties.isAlphabetic }
      let is_digit = { (c: Unicode.Scalar) in ("0"..."9").contains(c) }
      return text.unicodeScalars.first.map(is_letter) == true && !language.keywords.contains(text) &&
             text.unicodeScalars.allSatisfy { is_letter($0) || is_digit($0) }
   }

   private func require_valid(_ name: String, _ language: ScriptLanguage) throws
   {
      guard ScriptProject.is_free_name(name, language) else
      {
         throw DocumentError("\(JsonText.repr(name)) is not a valid name (letters, digits, _; not a keyword)")
      }
   }

   private func require_undeclared(_ name: String, _ outline: ScriptOutline) throws
   {
      guard outline.find(name) == nil else
      {
         throw DocumentError("\(JsonText.repr(name)) is declared already")
      }
   }

   /// Adds a declaration to the end of a source.
   /// - Returns: the line added.
   @discardableResult
   public func declare(_ wanted: Declaration, _ language: ScriptLanguage, _ outline: ScriptOutline) throws -> String
   {
      try require_valid(wanted.name, language)
      try require_undeclared(wanted.name, outline)
      let permanent = language.lifetimes[0]
      let line: String

      if wanted.is_variable
      {
         let range = wanted.range.map { " \($0.lowest)..\($0.highest)" } ?? ""
         line = "var \(wanted.name) : \(wanted.type) \(wanted.lifetime)\(range);"
      }
      else
      {
         line = "flag \(wanted.name)" + (wanted.lifetime == permanent ? "" : " : \(wanted.lifetime)") + ";"
      }

      try edit("declare \(wanted.name)")
      {
         let text = texts[wanted.source] ?? ""
         texts[wanted.source] = text + (text.isEmpty || text.hasSuffix("\n") ? "" : "\n") + line + "\n"
      }

      return line
   }

   /// Gives a declaration another name wherever the sources declare or use it. Labels and texts stay.
   /// - Returns: how many places changed.
   public func rename(_ old: String, to new: String, _ language: ScriptLanguage, _ outline: ScriptOutline) throws -> Int
   {
      try require_valid(new, language)

      guard let found = outline.find(old), found.kind != .map else
      {
         throw DocumentError("\(JsonText.repr(old)) is not a declared script, flag, variable, constant or native")
      }

      try require_undeclared(new, outline)
      return try edit("rename \(old)")
      {
         var count = 0

         for source in sources
         {
            guard let text = texts[source] else
            {
               continue
            }

            let tokens: [ScriptToken]

            do
            {
               tokens = try ScriptLexer.tokens(text, file: source, keywords: language.keywords)
            }
            catch
            {
               throw DocumentError("fix the syntax error first: \(words(for: error))")
            }

            let uses = ScriptUses.places(of: old, in: tokens)
            count += uses.count
            texts[source] = ScriptUses.replaced(uses.map { tokens[$0] }, old, with: new, in: text)
         }

         return count
      }
   }

   /// The source at a full path, or nil when it is none that can be edited.
   func source(at path: String) -> String?
   {
      let place = Files.real_path(path)
      return sources.first { texts[$0] != nil && Files.real_path(Files.join(Files.folder(of: self.path), $0)) == place }
   }

   /// Gives a source another text as one step.
   func change(_ source: String, to text: String, _ label: String) throws { try edit(label) { texts[source] = text } }

   /// Changes the texts of the sources by a function.
   func change_texts(_ change: (_ source: String, _ text: String) -> String)
   {
      for source in sources
      {
         texts[source] = texts[source].map { change(source, $0) }
      }
   }
}

/// Finds where the sources use a name.
enum ScriptUses
{
   /// Tokens from a declaration's first word to the "{" or "(" after its name.
   private static let HEAD_LENGTH = 2

   /// Which tokens name a declared script, flag, variable, constant or native. Labels, build variants, map names and
   /// the names of a native's parameters are none.
   static func places(of name: String, in tokens: [ScriptToken]) -> [Int]
   {
      var places: [Int] = []
      var depth = 0
      var script_depth: Int?
      var is_skipped = false

      for (index, token) in tokens.enumerated()
      {
         let before = index > 0 ? tokens[index - 1].text : nil
         let head = index >= HEAD_LENGTH ? tokens[index - HEAD_LENGTH].text : nil

         guard token.kind != .symbol else
         {
            switch token.text
            {
               case "{":
                  script_depth = script_depth ?? (head == "script" ? depth : nil)
                  depth += 1

               case "}":
                  depth -= 1
                  script_depth = script_depth == depth ? nil : script_depth

               case "(" where before == "game" || script_depth == nil && head == "native":
                  is_skipped = true

               case ")":
                  is_skipped = false

               default:
                  break
            }

            continue
         }

         guard token.kind == .name, token.text == name, !is_skipped, before != "goto", before != "map_scripts" else
         {
            continue
         }

         let is_label = index + 1 < tokens.count && tokens[index + 1].text == ":" &&
                        (before == nil || [";", "{", "}"].contains(before))
         places += is_label ? [] : [index]
      }

      return places
   }

   /// A source with some of its tokens, all with one text, replaced.
   static func replaced(_ tokens: [ScriptToken], _ old: String, with new: String, in source: String) -> String
   {
      let characters = Array(source.unicodeScalars)
      let starts = line_starts(characters)
      var made = String.UnicodeScalarView()
      var end = 0

      for token in tokens
      {
         let start = starts[token.line - 1] + token.column - 1
         made.append(contentsOf: characters[end..<start])
         made.append(contentsOf: new.unicodeScalars)
         end = start + old.unicodeScalars.count
      }

      made.append(contentsOf: characters[end...])
      return String(made)
   }

   /// Where each line starts.
   static func line_starts(_ characters: [Unicode.Scalar]) -> [Int]
   {
      return [0] + characters.indices.filter { characters[$0] == "\n" }.map { $0 + 1 }
   }
}
