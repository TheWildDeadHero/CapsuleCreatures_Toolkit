/// The block form of an owner's code: its rows, the statements to insert, and a form for the picked row.
///
/// It writes nothing itself: each change goes to the page as a function that changes a copy of the owner's tree.
final class BlockEditor
{
   /// The keys of the editor's controls.
   enum Key
   {
      static let ROWS = "blocks"
      static let PALETTE = "palette"

      static func field(_ name: String) -> String { "field \(name)" }
   }

   /// A change of the owner's tree. It may give the path of the statement to pick afterwards.
   typealias Change = (JsonObject) throws -> [Json]?

   /// What the page knows of the battle.
   struct Surroundings
   {
      let lists: OrderedMap<String, [String]>
      let palette: [LogicPalette.Entry]
      let look: LogicLook
   }

   private static let PALETTE_WIDTH = 200.0
   private static let FORM_HEIGHT = 330.0
   private static let INSERT_TIP = "Insert the palette's statement after the picked row, or into the picked block"

   /// Writes a change; says whether it was taken.
   var write: (_ label: String, _ change: @escaping Change) -> Bool = { _, _ in false }

   /// The values an expression can have at a place, or nil.
   var range: (_ path: [Json], _ text: String) -> ValueRange? = { _, _ in nil }

   /// Called with the handler of a picked row.
   var on_pick_handler: (Int) -> Void = { _ in }

   /// Called when the editor shows something else.
   var on_change: () -> Void = {}

   let fields = ExpressionFields()
   private(set) var tree: JsonObject?
   private(set) var is_editable = false
   private(set) var surroundings: Surroundings?
   private(set) var picked: BlockRows.Reference?
   private var rows = BlockRows(nil)
   private var template: Int?
   private var reads = ReadPicker()
   private var calls = CallPicker()

   init() { fields.on_typed = { [weak self] in self?.on_change() } }

   /// The picked row's part of the tree, or nil.
   var node: JsonObject?
   {
      guard let tree, let picked else
      {
         return nil
      }

      return (try? LogicTree.node(tree, picked.path))?.object
   }

   /// Gives it a tree to show; the picked row stays where there still is one.
   func show(_ tree: JsonObject?, editable: Bool, _ surroundings: Surroundings)
   {
      (self.tree, self.surroundings) = (tree, surroundings)
      is_editable = editable && tree != nil
      rows = BlockRows(tree)
      picked = picked.flatMap { rows.reference($0.id) }
   }

   /// Forgets what was picked and typed, as another owner is shown.
   func clear()
   {
      fields.clear()
      picked = nil
   }

   // -- picking ------------------------------------------------------------------------------------------------------

   private func pick(_ row: BlockRows.Reference?)
   {
      guard let row, row != picked else
      {
         return
      }

      fields.finish()
      fields.clear()
      picked = row
      row.handler.map(on_pick_handler)
      on_change()
   }

   /// Picks a handler's row, unless one inside it is picked.
   func pick_handler(_ index: Int)
   {
      if picked?.handler != index
      {
         fields.finish()
         fields.clear()
         picked = BlockRows.handler(index)
      }
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   private func edit(_ label: String, _ change: @escaping Change)
   {
      // What is being typed belongs to the tree before the change.
      guard is_editable, fields.finish() else
      {
         return
      }

      var path: [Json]?
      let is_done = write(label)
      { tree in
         path = try change(tree)
         return path
      }

      if is_done
      {
         fields.clear()
         picked = path.map { BlockRows.Reference(kind: .statement, path: $0) } ?? picked
         on_change()
      }
   }

   private func insert(_ index: Int?)
   {
      guard let index, let text = surroundings?.palette[index].text,
            let (block, place) = BlockRows.place(after: picked, in: tree) else
      {
         return
      }

      edit("Insert statement") { tree in
         block + [.int(try LogicTree.insert(tree, LogicTree.statement(text), into: block, at: place))]
      }
   }

   private func move(by delta: Int)
   {
      guard let path = picked?.path, picked?.kind == .statement, let index = path.last?.integer else
      {
         return
      }

      edit("Move statement") { tree in
         try LogicTree.move(tree, path, by: delta) ? path.dropLast() + [.int(index + delta)] : nil
      }
   }

   private func drop(_ dragged: String, at target: String, _ place: EntryList.DropPlace)
   {
      guard dragged != target, let from = rows.reference(dragged), from.kind == .statement, let tree,
            let to = rows.reference(target),
            let (block, index) = BlockRows.place(at: to, (try? LogicTree.node(tree, to.path))?.object, place) else
      {
         return
      }

      edit("Move statement") { try LogicTree.move($0, from.path, to: block, at: index) }
   }

   private func delete()
   {
      guard let path = picked?.path, picked?.kind == .statement else
      {
         return
      }

      edit("Delete statement") { tree in
         try LogicTree.delete(tree, path)
         return nil
      }
   }

   /// Writes one field of the picked row; says whether it was taken.
   func set(_ field: LogicTree.Field, _ text: String) -> Bool
   {
      guard is_editable, let path = picked?.path else
      {
         return false
      }

      return write("Edit \(field.name)")
      { tree in
         try LogicTree.set(tree, path, field, text)
         return nil
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   func view() -> Node
   {
      let is_statement = is_editable && picked?.kind == .statement
      var list = EntryList(rows.entries, selected: picked?.id) { [weak self] in self?.pick(self?.rows.reference($0)) }

      if is_editable
      {
         list.drop = { [weak self] in self?.drop($0, at: $1, $2) }
      }

      let blocks = Node.column(
         Node(.list(list)).with(key: Key.ROWS, fills: true),
         .row(.button("Up") { [weak self] in self?.move(by: -1) }.with(key: "statement up", enabled: is_statement),
              .button("Down") { [weak self] in self?.move(by: 1) }.with(key: "statement down", enabled: is_statement),
              .button("Delete") { [weak self] in self?.delete() }.with(enabled: is_statement)))

      return .split(is_horizontal: false,
                    .split(is_horizontal: true, blocks.with(fills: true),
                           palette.with(width: BlockEditor.PALETTE_WIDTH))
                       .with(fills: true),
                    .scroll(.column(form, pickers)).with(height: BlockEditor.FORM_HEIGHT))
   }

   private var palette: Node
   {
      let templates = Array((surroundings?.palette ?? []).enumerated())
      var groups: [String] = []
      templates.forEach { groups += groups.contains($0.element.group) ? [] : [$0.element.group] }

      let entries = groups.map { group in
         let items = templates.filter { $0.element.group == group }.map { index, template in
            ListEntry(String(index), template.label, style: template.text == nil ? .muted : .normal,
                      tip: template.text ?? "the battle has no name for it yet")
         }
         var entry = ListEntry(group, group, style: .heading, entries: items)
         entry.tint = BlockRows.GROUP_COLORS[group]
         return entry
      }
      let list = EntryList(entries, selected: template.map(String.init),
                           activate: { [weak self] in self?.insert(Int($0)) })
      { [weak self] in
         self?.template = Int($0)
         self?.on_change()
      }
      let has_template = template.flatMap { index in templates.first { $0.offset == index } }?.element.text != nil

      return .column(Node(.list(list)).with(key: Key.PALETTE, fills: true),
                     .button("Insert") { [weak self] in self?.insert(self?.template) }
                        .with(tip: BlockEditor.INSERT_TIP, enabled: is_editable && has_template))
   }

   private var pickers: Node?
   {
      let first = picked == nil ? nil : expression_fields.first.map { Key.field($0.name) }

      guard let surroundings, let first, is_editable else
      {
         return nil
      }

      let insert = { [weak self] (text: String) -> Void in self?.fields.insert(text, otherwise: first) }
      return .column(
         reads.view(surroundings.lists, change: { [weak self] in
            self?.reads = $0
            self?.on_change()
         }, insert: insert),
         calls.view(change: { [weak self] in
            self?.calls = $0
            self?.on_change()
         }, insert: insert))
   }
}
