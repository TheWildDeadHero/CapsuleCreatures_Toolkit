import Foundation

/// The effect code of the battle's entries: one block for each owner, in the effect sources. Changes run inside
/// `BattleProject.edit`.
public enum LogicOwners
{
   private static let DEFAULT_FOLDER = "effects"
   private static let GLOBAL_SOURCE = "field"
   private static let SEPARATOR: Character = ":"

   /// What the members of an owner are.
   static let MEMBER_KEYS = ["on", "phase", "point", "sub"]

   /// The kinds of owners with the list naming each; the game's own rules have none.
   public static let KIND_LISTS = LogicSources.LOGIC_KINDS

   /// The kind of the game's own rules, which name no entry.
   public static let GLOBAL_KIND = LogicSources.GLOBAL_KIND

   /// Every kind of owner.
   public static let KINDS = KIND_LISTS.keys + [GLOBAL_KIND]

   /// An owner with code.
   public struct Row
   {
      public let kind: String
      public let name: String

      /// The source as the manifest lists it, and the block's first line.
      public let file: String
      public let line: Int
      public let handlers: Int
   }

   /// A member of an owner.
   public struct Handler
   {
      /// Its place among the owner's handlers, comments counted: a part of its path.
      public let index: Int

      /// "on", "phase", "point" or "sub", and the name after it.
      public let member: String
      public let name: String
      public let per_foe: Bool

      /// Its condition, or empty.
      public let when: String
      public let statements: Int
   }

   // -- finding ------------------------------------------------------------------------------------------------------

   static func check_kind(_ kind: String) throws
   {
      guard KINDS.contains(kind) else
      {
         throw DocumentError("unknown owner kind \(JsonText.repr(kind)) (a battle's logic has " +
                             "\(BattleChecks.listed(KINDS)))")
      }
   }

   static func is_comment(_ node: JsonObject) -> Bool { node.text("stmt") == "comment" }

   /// The owners with code, in the order of the files.
   public static func rows(_ project: BattleProject, kind: String? = nil) throws -> [Row]
   {
      if let kind
      {
         try check_kind(kind)
      }

      return try project.logic_sources().flatMap { source in
         source.owners.filter { kind == nil || $0.kind == kind }.map { owner in
            Row(kind: owner.kind, name: owner.name, file: source.path, line: owner.line,
                handlers: owner.node.objects("handlers").count { !is_comment($0) })
         }
      }
   }

   /// The kind and the name of a reference like "move:Splash"; a name alone has no kind.
   public static func split(_ reference: String) -> (kind: String?, name: String)
   {
      let parts = reference.split(separator: SEPARATOR, maxSplits: 1, omittingEmptySubsequences: false)
      let has_kind = parts.count > 1 && KINDS.contains(String(parts[0]))
      return has_kind ? (String(parts[0]), String(parts[1])) : (nil, reference)
   }

   private static func find(_ project: BattleProject, _ reference: String) throws -> (source: LogicSource, index: Int)
   {
      let (kind, name) = split(reference)
      let found = try project.logic_sources().flatMap { source in
         source.owners.indices.filter {
            source.owners[$0].name == name && (kind == nil || source.owners[$0].kind == kind)
         }.map { (source, $0) }
      }

      guard let first = found.first else
      {
         throw DocumentError("no logic for \(JsonText.repr(reference)) (add it with: effect add KIND NAME)")
      }

      guard found.count == 1 else
      {
         let kinds = found.map { "\($0.0.owners[$0.1].kind):\(name) in \($0.0.path)" }
         throw DocumentError("\(JsonText.repr(reference)) is not unique (\(BattleChecks.listed(kinds))); name it as " +
                             "kind:name")
      }

      return first
   }

   static func place(_ project: BattleProject, _ reference: String) throws -> (source: LogicSource, index: Int)
   {
      return try find(project, reference)
   }

   /// The source an owner is in.
   public static func file(_ project: BattleProject, _ reference: String) throws -> String
   {
      return try find(project, reference).source.path
   }

   /// An owner's tree, for changes; `set_tree` writes it back.
   public static func tree(_ project: BattleProject, _ reference: String) throws -> JsonObject
   {
      let (source, index) = try find(project, reference)
      let copy = source.owners[index].node.copy()
      return JsonObject([("schema", .string(EffectLanguage.SCHEMA))] + Array(copy.entries))
   }

   /// An owner's block as its file has it.
   public static func text(_ project: BattleProject, _ reference: String) throws -> String
   {
      let (source, index) = try find(project, reference)
      return source.text(of: source.owners[index])
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func parse_owner(_ text: String, _ what: String) throws -> JsonObject
   {
      let items: [JsonObject]

      do
      {
         items = try EffectParser.parse(text, what).tree.objects("owners")
      }
      catch
      {
         throw DocumentError(words(for: error))
      }

      guard items.count == 1, items[0].has("owner") else
      {
         throw DocumentError("\(what): give exactly one owner block (no comments outside it)")
      }

      return items[0]
   }

   private static func check_tree(_ tree: JsonObject) throws -> JsonObject
   {
      let node: JsonObject

      do
      {
         node = try EffectFormatter.tree(from: .object(tree))
      }
      catch
      {
         throw DocumentError("not an owner AST: \(words(for: error))")
      }

      node.remove("schema")

      guard node.has("owner") else
      {
         throw DocumentError("not an owner AST (it has no \"owner\")")
      }

      let text: String

      do
      {
         text = try LogicSource.text(node)
      }
      catch
      {
         throw DocumentError("the AST is malformed (\(words(for: error)))")
      }

      guard try Json.object(parse_owner(text + "\n", "the formatted owner")) == .object(node) else
      {
         throw DocumentError("the AST does not round-trip through the formatter (a node is malformed)")
      }

      return node
   }

   private static func write(_ source: LogicSource, _ changes: [Int: String?], _ label: String) throws
   {
      try EffectSource.write(source.document, source.text(replacing: changes), label)
   }

   /// Replaces an owner's code by a tree; only that block of its file changes. The owner keeps its kind.
   public static func set_tree(_ project: BattleProject, _ reference: String, _ tree: JsonObject,
                               label: String = "Edit logic") throws
   {
      let (source, index) = try find(project, reference)
      let node = try check_tree(tree)
      let kind = source.owners[index].kind

      guard node.child("owner")?.text("kind") == kind else
      {
         throw DocumentError("an owner keeps its kind (\(kind))")
      }

      try write(source, [index: LogicSource.text(node)], label)
   }

   /// Replaces an owner's block by text, as written: one block of the same owner.
   public static func set_text(_ project: BattleProject, _ reference: String, _ text: String,
                               label: String = "Edit logic") throws
   {
      let (source, index) = try find(project, reference)
      let owner = source.owners[index]
      let given = try parse_owner(text, source.path).child("owner")
      let (kind, name) = (given?.text("kind") ?? "", given?.text("name") ?? "")

      guard kind == owner.kind, name == owner.name else
      {
         throw DocumentError("the text is the logic of \(kind) \(JsonText.repr(name)), not of \(owner.kind) " +
                             JsonText.repr(owner.name))
      }

      try write(source, [index: text.trimmingCharacters(in: ["\n"])], label)
   }

   /// Replaces a whole source's text as written; `LogicCheck` tells what is wrong with it.
   public static func set_source_text(_ project: BattleProject, _ path: String, _ text: String,
                                      label: String = "Edit logic text") throws
   {
      try EffectSource.write(try project.effect_source(path), text, label)
   }

   /// The entries an owner of a kind can be; for the game's own rules those there are.
   static func entry_names(_ project: BattleProject, _ kind: String) throws -> [String]
   {
      return try KIND_LISTS[kind].map(project.names_of) ?? rows(project, kind: kind).map(\.name)
   }

   /// Where new code of a kind goes: the source with that kind already, else the one named after its list, else the
   /// first.
   private static func default_source(_ project: BattleProject, _ kind: String) throws -> String?
   {
      if let source = try project.logic_sources().first(where: { $0.owners.contains { $0.kind == kind } })
      {
         return source.path
      }

      let stem = KIND_LISTS[kind] ?? GLOBAL_SOURCE
      let named = project.effect_paths.first { Files.name(of: $0) == stem + EffectSource.SUFFIX }
      return named ?? project.effect_paths.first
   }

   private static func check_free(_ project: BattleProject, _ kind: String, _ name: String,
                                  where_: Bool = false) throws
   {
      if let row = try rows(project).first(where: { $0.kind == kind && $0.name == name })
      {
         throw DocumentError("\(kind) \(JsonText.repr(name)) already has logic" + (where_ ? " (in \(row.file))" : ""))
      }
   }

   private static func missing(_ kind: String, _ name: String) -> DocumentError
   {
      return DocumentError("no \(kind) \(JsonText.repr(name)) in the battle manifest's \(KIND_LISTS[kind] ?? "")")
   }

   /// Adds an empty block for an entry at the end of a source, and says which. Without any source, a new one named
   /// after the kind's list is listed.
   @discardableResult
   public static func add(_ project: BattleProject, _ kind: String, _ name: String, file: String? = nil,
                          label: String = "Add logic") throws -> String
   {
      try check_kind(kind)

      if kind == GLOBAL_KIND
      {
         guard !name.trimmed.isEmpty else
         {
            throw DocumentError("a global rule needs a name")
         }
      }
      else if try !entry_names(project, kind).contains(name)
      {
         throw missing(kind, name)
      }

      try check_free(project, kind, name, where_: true)
      let known = try file ?? default_source(project, kind)
      let path = known ?? "\(DEFAULT_FOLDER)/\(KIND_LISTS[kind] ?? GLOBAL_SOURCE)\(EffectSource.SUFFIX)"
      let source = try known == nil ? project.start_effect_source(path) : project.effect_source(path)
      let owner: Json = ["kind": .string(kind), "name": .string(name)]
      let block = try LogicSource.text(JsonObject([("owner", owner), ("handlers", [])]))
      let text = EffectSource.text(of: source)
      let head = text.is_blank ? "" : text.replacing_trailing_lines() + "\n\n"
      try EffectSource.write(source, head + block + "\n", label)
      return path
   }

   /// Removes an owner's code; its entry and the comments above it stay.
   public static func remove(_ project: BattleProject, _ reference: String, label: String = "Remove logic") throws
   {
      let (source, index) = try find(project, reference)
      try write(source, [index: String?.none], label)
   }

   /// Gives an owner's code to another entry of its kind.
   public static func rename(_ project: BattleProject, _ reference: String, to new: String,
                             label: String = "Rename logic") throws
   {
      let (source, index) = try find(project, reference)
      let owner = source.owners[index]

      guard new != owner.name else
      {
         return
      }

      if owner.kind != GLOBAL_KIND, try !entry_names(project, owner.kind).contains(new)
      {
         throw missing(owner.kind, new)
      }

      try check_free(project, owner.kind, new)
      let node = owner.node.copy()
      node.child("owner")?["name"] = .string(new)
      try write(source, [index: LogicSource.text(node)], label)
   }

   /// The sources whose text is not in its canonical form, with that form; `write` puts it in place.
   @discardableResult
   public static func format(_ project: BattleProject, write: Bool = false,
                             label: String = "Format logic") throws -> OrderedMap<String, String>
   {
      var changed: OrderedMap<String, String> = OrderedMap()

      for source in try project.logic_sources()
      {
         let canonical = try EffectFormatter.format(source.tree)

         guard canonical != source.text else
         {
            continue
         }

         changed[source.path] = canonical

         if write
         {
            try EffectSource.write(source.document, canonical, label)
         }
      }

      return changed
   }

   /// One source's canonical text.
   public static func canonical_text(_ project: BattleProject, _ path: String) throws -> String
   {
      return try EffectFormatter.format(try project.logic_source(path).tree)
   }

   // -- handlers -----------------------------------------------------------------------------------------------------

   private static func member(of handler: JsonObject) -> String? { MEMBER_KEYS.first(where: handler.has) }

   /// An owner's members, without comments.
   public static func handlers(_ project: BattleProject, _ reference: String) throws -> [Handler]
   {
      let (source, index) = try find(project, reference)

      return try source.owners[index].node.objects("handlers").enumerated().compactMap { index, handler in
         guard let member = member(of: handler) else
         {
            return nil
         }

         let when = try handler.has("when") ? EffectFormatter.format_expression(handler["when"]) : ""
         return Handler(index: index, member: member, name: handler.text(member) ?? "",
                        per_foe: handler[EffectHooks.PER_FOE_WORD].is_truthy, when: when,
                        statements: handler.array("body")?.count ?? 0)
      }
   }

   /// The hooks, phases, points and subs each owner has, for a filter by them.
   public static func member_names(_ project: BattleProject) throws -> OrderedMap<OwnerKey, [String]>
   {
      var found: OrderedMap<OwnerKey, [String]> = OrderedMap()

      for owner in try project.logic_sources().flatMap(\.owners)
      {
         let key = OwnerKey(owner.kind, owner.name)
         let names = owner.node.objects("handlers").compactMap { handler in member(of: handler).flatMap(handler.text) }
         found[key] = (found[key] ?? []) + names
      }

      return found
   }

   /// A member's head as the source has it: `on switch_in per_foe when holder.alive`.
   public static func text(ofHandler handler: JsonObject) -> String
   {
      return EffectFormatter.head(of: handler, is_handler: true)
   }

   /// A statement's first line without its block: `if holder.alive`.
   public static func text(ofStatement statement: JsonObject) -> String
   {
      return EffectFormatter.head(of: statement, is_handler: false)
   }
}

extension String
{
   /// Without the line ends at its end.
   fileprivate func replacing_trailing_lines() -> String
   {
      return String(reversed().drop { $0 == "\n" }.reversed())
   }
}
