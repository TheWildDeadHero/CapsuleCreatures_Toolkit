/// A JSON file as a tree, to look at only.
final class DataFilePanel: Panel
{
   /// The key of its tree.
   static let TREE = "values"

   private static let TITLE = "Open data file"
   private static let SEPARATOR = "/"

   private let file: JsonFile
   private var picked: String?

   init(_ file: JsonFile)
   {
      self.file = file
      super.init()
   }

   /// Shows a JSON file in a window of its own; asks for the file when none is given.
   static func open(_ given: String? = nil, _ host: PanelHost)
   {
      guard let path = given ?? host.open_file(FileQuestion("Open data file (read-only)", ["json"])) else
      {
         return
      }

      do
      {
         let file = try JsonFile(path: path)
         host.show_window("\(Files.name(of: file.path)) (read-only)", DataFilePanel(file))
      }
      catch
      {
         host.tell(TITLE, words(for: error))
      }
   }

   private static func entries(_ node: JsonNode, _ path: String) -> [ListEntry]
   {
      return node.children.enumerated().map { place, child in
         // Names may hold any character, so places name an entry.
         let id = path + SEPARATOR + String(place)
         return ListEntry(id, child.name, detail: child.node.summary, starts_open: false,
                          read: child.node.has_children ? { entries(child.node, id) } : nil)
      }
   }

   override func view() -> Node
   {
      let list = EntryList(DataFilePanel.entries(JsonNode(file.data), ""), selected: picked)
      { [weak self] in
         self?.picked = $0
         self?.refresh()
      }
      return .column(.label(file.banner), Node(.list(list)).with(key: DataFilePanel.TREE, fills: true))
   }
}
