/// The navigator's groups, each with the file its pages edit.
public enum BattleGroup: String, CaseIterable
{
   case content, structure, logic

   var title: String
   {
      switch self
      {
         case .content: return "Content"
         case .structure: return "Structure"
         case .logic: return "Logic"
      }
   }

   /// The document the group's pages edit, unless a page names another one.
   func document(of project: BattleProject) -> Document
   {
      switch self
      {
         case .content: return project.battle
         case .structure: return project.structure
         case .logic: return project.ruleset
      }
   }
}

/// A page of the battle data's navigator: one subject, such as the moves or the chart.
///
/// It reads the project anew each time it is shown, so it holds only what is picked, never data. Names of the game's
/// concepts come from `word`, since a game may call its parties "Trainers".
class BattlePanel: Panel
{
   /// Called after a change, for what lies outside the page.
   var on_edit: () -> Void = {}

   /// Brings another page to the front by its id and lets it pick an entry, or nil for none; says whether it could.
   var on_show: (_ page: String, _ entry: String?) -> Bool = { _, _ in false }

   let project: BattleProject

   /// The document the last change went to, when it was not the page's own.
   private weak var last_changed: Document?

   required init(_ project: BattleProject)
   {
      self.project = project
      super.init()
   }

   // -- what a page gives ---------------------------------------------------------------------------------------------

   /// Its name in the program, as the Python editor calls it.
   var id: String { "" }

   /// Its name in the navigator, in the game's words.
   var title: String { "" }

   var group: BattleGroup { .content }

   /// Whether it changes anything: a page that only shows has nothing to undo.
   var is_editing: Bool { true }

   /// The document it edits.
   var own_document: Document { group.document(of: project) }

   /// Picks an entry another page asks for; says whether there is one.
   func pick(_ entry: String) -> Bool { false }

   /// Called when the page comes to the front.
   func appear() {}

   /// Stops what runs by itself and takes what is still being typed.
   func leave() {}

   /// Stops what runs beside the window, which closes now.
   func stop() {}

   // -- changes -------------------------------------------------------------------------------------------------------

   /// The document Undo and Redo work on: the page's own, or the one its last change went to instead.
   var document: Document
   {
      let own = own_document
      return last_changed.flatMap { $0 !== own && $0.undo_label != nil ? $0 : nil } ?? own
   }

   /// Runs a change of the battle data as one undo step; a refusal is told.
   @discardableResult
   func change(_ label: String, _ work: () throws -> Void) -> Bool
   {
      return follow { attempt(label) { try project.edit(label, work) } }
   }

   /// Runs a change that makes its own undo step.
   @discardableResult
   func step(_ label: String, _ work: () throws -> Void) -> Bool { follow { attempt(label, work) } }

   private func follow(_ run: () -> Bool) -> Bool
   {
      let revisions = project.edited_documents.map { (ObjectIdentifier($0), $0.revision) }
      let before = Dictionary(revisions) { first, _ in first }
      let is_done = run()
      let changed = project.edited_documents.filter { before[ObjectIdentifier($0)] != $0.revision }

      if is_done
      {
         last_changed = changed.contains { $0 === own_document } ? nil : changed.first
         on_edit()
      }

      return is_done
   }

   // -- helpers -------------------------------------------------------------------------------------------------------

   /// The game's word for a concept, such as "party".
   func word(_ concept: String, many: Bool = false) -> String
   {
      return (try? BattleWords.term(project, concept, many: many)) ?? concept
   }

   /// Asks for a name; nil when cancelled or left empty.
   func ask(_ title: String, _ label: String = "Name:", start: String = "") -> String?
   {
      let typed = host.ask_text(title, label, start: start)?.trimmed
      return typed?.isEmpty == true ? nil : typed
   }

   /// Shows an owner's logic, "kind:name", on the Effects page.
   func open_logic(_ owner: String)
   {
      if !on_show(BattlePage.EFFECTS, owner)
      {
         say("\(owner): not among the Effects page's owners")
      }
   }

   /// What the compiler says about the data, for every platform the game builds for.
   var compile_line: Node
   {
      let problems = project.target_problems()
      return problems.isEmpty ? .label("Compiles.", .muted)
                              : .label("Not compiling: \(problems.joined(separator: "\n"))", .error)
   }

   /// A name that still exists, else the first; nil when there is none.
   static func kept(_ name: String?, in names: [String]) -> String?
   {
      return name.flatMap { names.contains($0) ? $0 : nil } ?? names.first
   }
}
