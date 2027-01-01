/// A tab of the Assets page.
class AssetPanel: Panel
{
   /// Called after a change, for what lies outside the tab.
   var on_edit: () -> Void = {}

   let workspace: AssetWorkspace

   init(_ workspace: AssetWorkspace)
   {
      self.workspace = workspace
      super.init()
   }

   var project: AssetProject { workspace.project }

   /// The document Undo and Redo work on.
   var document: Document { project.document }

   /// Documents of the tab's own that are saved with the manifest.
   var own_documents: [Document] { [] }

   /// Called when the tab comes to the front.
   func appear() {}

   /// Puts what is still being typed into the document.
   func finish_typing() {}

   /// Stops what runs by itself while the tab is shown.
   func leave() { finish_typing() }

   /// Runs a change of a document, the manifest unless given, as one undo step; a refusal is told.
   @discardableResult
   func change(_ label: String, in changed: Document? = nil, _ work: () throws -> Void) -> Bool
   {
      let is_done = attempt(label) { try (changed ?? project.document).edit(label, work) }
      on_edit()
      return is_done
   }

   /// Asks for a key or a name; nil when cancelled or left empty.
   func ask(_ title: String, _ label: String = "Key:", start: String = "") -> String?
   {
      let typed = host.ask_text(title, label, start: start)?.trimmed
      return typed?.isEmpty == true ? nil : typed
   }

   /// The assets of a kind as a list's entries: those that don't compile are marked, with the reason.
   func entries(_ kind: String) -> [ListEntry]
   {
      return project.keys(kind).map { key in
         let error = workspace.reports[key]?.error
         return ListEntry(key, key, style: error == nil ? .normal : .error, tip: error)
      }
   }

   /// A key that still exists, else the first; nil when there is none.
   static func kept(_ key: String?, in keys: [String]) -> String?
   {
      return key.flatMap { keys.contains($0) ? $0 : nil } ?? keys.first
   }
}
