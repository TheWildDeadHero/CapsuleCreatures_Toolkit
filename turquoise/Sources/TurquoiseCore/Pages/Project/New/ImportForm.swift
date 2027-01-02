/// The form to pick maps and tilesets of another world with. It shows what importing the ticked ones brings along.
final class ImportForm: Panel
{
   static let ACTION = "Import"

   /// The keys of its lists.
   static let MAPS = "maps"
   static let TILESETS = "tilesets"

   private static let LIST_HEIGHT = 240.0
   private static let PREVIEW_HEIGHT = 120.0
   private static let HELP = "Tick what to import. A map brings the tilesets it draws from, their sheet images and " +
                             "the behaviors its cells use."

   private let task: WorldImport

   /// What the form is for, above the lists.
   private let intro: String?
   private var ticked: [String: Set<String>]

   /// - Parameter ticks_maps: whether every map starts ticked.
   init(_ task: WorldImport, intro: String? = nil, ticks_maps: Bool = false)
   {
      self.task = task
      self.intro = intro
      ticked = [ImportForm.MAPS: ticks_maps ? Set(task.source.map_names) : []]
      super.init()
   }

   private func names(_ list: String) -> [String]
   {
      return list == ImportForm.MAPS ? task.source.map_names : task.source.tileset_names
   }

   private func chosen(_ list: String) -> [String] { names(list).filter { ticked[list]?.contains($0) == true } }

   var maps: [String] { chosen(ImportForm.MAPS) }
   var tilesets: [String] { chosen(ImportForm.TILESETS) }

   private func set(_ list: String, _ names: [String], _ is_on: Bool)
   {
      let now = ticked[list] ?? []
      ticked[list] = is_on ? now.union(names) : now.subtracting(names)
      refresh()
   }

   override func view() -> Node
   {
      let (lines, is_refused) = preview()
      return .column(
         intro.map { .label($0) },
         .label(ImportForm.HELP),
         .row(list(ImportForm.MAPS, "Maps"), list(ImportForm.TILESETS, "Tilesets")),
         .scroll(.label(lines.joined(separator: "\n"), is_refused ? .error : .normal)).with(
            height: ImportForm.PREVIEW_HEIGHT))
   }

   private func list(_ key: String, _ title: String) -> Node
   {
      let entries = names(key).map { ListEntry($0, $0, ticked: ticked[key]?.contains($0) == true) }
      let list = EntryList(entries, selected: nil, tick: { [weak self] in self?.set(key, [$0], $1) }) { _ in }
      let every = names(key)
      return .group(title, .column(
         Node(.list(list)).with(key: key, height: ImportForm.LIST_HEIGHT),
         .row(.button("All") { [weak self] in self?.set(key, every, true) },
              .button("None") { [weak self] in self?.set(key, every, false) }))).with(fills: true)
   }

   /// What the import would do, or why it can't be done.
   private func preview() -> (lines: [String], is_refused: Bool)
   {
      guard !maps.isEmpty || !tilesets.isEmpty else
      {
         return (["Nothing ticked yet."], false)
      }

      do
      {
         return (try ImportForm.lines(task.plan(maps: maps, tilesets: tilesets)), false)
      }
      catch
      {
         return (["Can't import: \(words(for: error))"], true)
      }
   }

   private static func lines(_ plan: WorldImport.Plan) -> [String]
   {
      func imported(_ old: String, _ new: String) -> String { "imported" + (new == old ? "" : " as \(new)") }

      let tilesets = plan.tilesets.map {
         "tileset \($0.old): " + ($0.is_shared ? "already here, reused" : imported($0.old, $0.new))
      }
      let added = [("behaviors", plan.behaviors), ("vehicle classes", plan.modes), ("map tags", plan.tags),
                   ("object kinds", plan.kinds)].filter { !$0.1.isEmpty }
      return tilesets + plan.maps.map { "map \($0.old): \(imported($0.old, $0.new))" } +
         added.map { "\($0.0) added: \($0.1.joined(separator: ", "))" } +
         plan.notes.filter { !$0.contains("reused") && !$0.contains("imported as") }
   }
}
