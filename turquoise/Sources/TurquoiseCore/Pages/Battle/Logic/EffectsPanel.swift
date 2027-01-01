/// The Effects page: the code of every owner (moves, passives, items, conditions, the game's own rules) in the battle's
/// effect sources.
///
/// From left to right: the owners, the picked one's handlers with what they cost, and its code twice: as blocks and as
/// the text of its file. Both show the same tree. A change of a block writes only that owner's part of the file; typed
/// text is taken after a pause, and while it can't be read the blocks keep the last version that could be.
final class EffectsPanel: BattlePanel
{
   /// The keys of the page's controls.
   enum Key
   {
      static let OWNERS = "owners"
      static let HANDLERS = "handlers"
      static let SOURCE = "source"
      static let PROBLEMS = "problems"
      static let GROUPING = "Group"
      static let HAS_LOGIC = "Has logic"
      static let USES = "Uses"
      static let HOOK = "Runs on"
      static let PER_FOE = "per_foe (for each foe)"
      static let BUDGET = "budget"
   }

   private static let OWNERS_WIDTH = 220.0
   private static let HANDLERS_WIDTH = 260.0
   private static let TEXT_WIDTH = 460.0
   private static let PLACE_SEPARATOR: Character = "\t"

   // What is picked and how the owners are shown.
   var owner: OwnerKey?
   var handler: Int?
   var by_file = false
   var only_with_logic = true
   var used_hook: String?

   /// The hook, phase or point picked for a handler, and whether it is for each foe.
   var member: Member?
   var is_per_foe = false

   /// The handler `member` was read from last; another one is read anew.
   var member_of = ""

   // What the sources hold now; `read` finds it.
   private(set) var rows: [LogicOwners.Row] = []
   private(set) var tree: JsonObject?
   private(set) var is_editable = false
   private(set) var path: String?

   /// Whether some source can't be read, and the first problem of that kind.
   private(set) var is_broken = false
   private(set) var syntax_problem: LogicCheck.Problem?

   let typed = TypedText()
   let blocks = BlockEditor()
   var target: CodeField.Target?
   private(set) var targets = 0

   /// The language's words with the battle's names, and the revisions they were gathered at.
   private var gathered: (revisions: [Int], surroundings: BlockEditor.Surroundings)?

   required init(_ project: BattleProject)
   {
      super.init(project)
      blocks.on_change = { [weak self] in self?.refresh() }
      blocks.write = { [weak self] in self?.change_tree($0, $1) ?? false }
      blocks.range = { [weak self] in self?.range($0, $1) }
      blocks.on_pick_handler = { [weak self] in self?.follow_handler($0) }
   }

   override var id: String { BattlePage.EFFECTS }
   override var title: String { "Effects" }
   override var group: BattleGroup { .logic }

   /// The source the picked owner is in, or the one shown.
   override var own_document: Document
   {
      return (row?.file ?? path).flatMap { try? project.effect_source($0) } ?? project.battle
   }

   override func leave()
   {
      blocks.fields.finish()
      typed.finish()
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   var reference: String? { owner.map { "\($0.kind):\($0.name)" } }

   /// The picked owner's row; nil for an entry without code.
   var row: LogicOwners.Row? { rows.first { $0.kind == owner?.kind && $0.name == owner?.name } }

   var surroundings: BlockEditor.Surroundings
   {
      let revisions = project.revisions

      if let gathered, gathered.revisions == revisions
      {
         return gathered.surroundings
      }

      let found = BlockEditor.Surroundings(lists: LogicNames.lists(project), palette: LogicPalette.entries(project),
                                           look: LogicLook(project))
      gathered = (revisions, found)
      return found
   }

   /// Reads the sources as they are now.
   func read()
   {
      let found = try? LogicOwners.rows(project)
      is_broken = found == nil
      rows = found ?? rows
      let paths = project.effect_paths
      path = row?.file ?? path.flatMap { paths.contains($0) ? $0 : nil } ?? paths.first

      let problem = { [project] (path: String) in try? LogicCheck.source_problem(project, path) }
      let own_problem = path.flatMap(problem)
      syntax_problem = own_problem ?? (is_broken ? paths.lazy.compactMap(problem).first : nil)

      if let reference, row != nil
      {
         // Without a readable file the blocks keep what they showed.
         tree = own_problem == nil ? try? LogicOwners.tree(project, reference) : tree
      }
      else if !is_broken || owner == nil
      {
         tree = nil
      }

      is_editable = row != nil && own_problem == nil && tree != nil
      read_handler()
      blocks.show(tree, editable: is_editable, surroundings)
   }

   private func range(_ path: [Json], _ text: String) -> ValueRange?
   {
      return reference.flatMap { try? LogicCheck.range(project, $0, path, text) }
   }

   // -- picking ------------------------------------------------------------------------------------------------------

   /// An entry for `pick` that also names a place in a source.
   static func entry(_ owner: String, _ path: String, line: Int, column: Int) -> String
   {
      return [owner, path, String(line), String(column)].joined(separator: String(PLACE_SEPARATOR))
   }

   /// Picks an owner, "kind:name" or a name alone, or an `entry` with a place.
   override func pick(_ entry: String) -> Bool
   {
      let separator = EffectsPanel.PLACE_SEPARATOR
      let parts = entry.split(separator: separator, omittingEmptySubsequences: false).map(String.init)
      let place = parts.dropFirst(2).compactMap { Int($0) }
      leave()
      read()
      let (given, name) = LogicOwners.split(parts[0])

      guard let kind = given ?? rows.first(where: { $0.name == name })?.kind else
      {
         return false
      }

      let has_logic = rows.contains { $0.kind == kind && $0.name == name }

      guard has_logic || (try? LogicOwners.entry_names(project, kind))?.contains(name) == true else
      {
         return false
      }

      // The filters must not hide it.
      only_with_logic = only_with_logic && has_logic
      used_hook = nil
      show(OwnerKey(kind, name))

      if place.count > 1
      {
         go_to(parts[1], line: place[0], column: place[1])
      }

      return true
   }

   /// Shows another owner's code.
   func show(_ key: OwnerKey)
   {
      leave()
      (owner, handler, tree, member_of) = (key, nil, nil, "")
      blocks.clear()
      read()

      if let row
      {
         show_place(line: row.line, column: 1, takes_focus: false)
      }

      refresh()
   }

   private func show_place(line: Int, column: Int, takes_focus: Bool = true)
   {
      targets += 1
      target = CodeField.Target(number: targets, line: max(line, 1), column: max(column, 1), takes_focus: takes_focus)
   }

   /// Shows a place of a source with the owner around it.
   func go_to(_ file: String, line: Int, column: Int)
   {
      if !file.isEmpty, file != path
      {
         leave()

         if let around = rows.last(where: { $0.file == file && $0.line <= max(line, 1) })
         {
            (owner, handler, tree, member_of) = (OwnerKey(around.kind, around.name), nil, nil, "")
         }
         else
         {
            // No owner is there to be read, such as in a file that never could be.
            (owner, handler, tree) = (nil, nil, nil)
         }

         blocks.clear()
         path = file
      }

      if line > 0
      {
         show_place(line: line, column: column)
      }

      refresh()
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      read()

      return .split(is_horizontal: true, owners_view.with(width: EffectsPanel.OWNERS_WIDTH),
                    handlers_view.with(width: EffectsPanel.HANDLERS_WIDTH),
                    .column(banner,
                            .split(is_horizontal: true, blocks.view().with(fills: true),
                                   source_view.with(width: EffectsPanel.TEXT_WIDTH)).with(fills: true),
                            summary).with(fills: true))
   }

   private var banner: Node?
   {
      guard let syntax_problem else
      {
         return nil
      }

      let text = "Does not parse: \(syntax_problem.text). The blocks show the last version that parsed (read only " +
                 "until the text parses again)."
      return .row(.label(text, .error).with(fills: true),
                  .button("Go to") { [weak self] in
                     self?.go_to(syntax_problem.file, line: syntax_problem.line, column: syntax_problem.column)
                  }.with(tip: "Show the error in the text"))
   }

   private var summary: Node
   {
      let problems = LogicCheck.of(project).problems
      let errors = problems.count { $0.is_error }
      return problems.isEmpty ? .label("The logic checks.", .muted)
             : .label("\(errors) error(s), \(problems.count - errors) warning(s) in the logic",
                      errors > 0 ? .error : .warning)
   }
}
