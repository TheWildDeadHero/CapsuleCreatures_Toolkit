/// Content > Test save: a save of the game to test with. Its bag, boxes, nursery, step counters and the game's own
/// block are changed here, and the build's save file is written from them. A test save is a file of its own, written
/// after each change, so Undo doesn't reach it.
final class TestSavePanel: BattlePanel
{
   /// The keys of the page's controls.
   enum Control
   {
      static let BAG = "bag"
      static let COUNT = "count"
      static let BOXED = "boxed"
      static let BOXED_SPECIES = "boxed_species"
      static let BOXED_LEVEL = "boxed_level"
      static let BOXED_STEPS = "boxed_steps"
      static let NURSERY = "nursery"
      static let HELD = "held"
      static let HELD_SPECIES = "held_species"
      static let HELD_LEVEL = "held_level"
      static let HELD_GAINED = "held_gained"
      static let RESULT = "result"
      static let RESULT_IS_EGG = "result_is_egg"
      static let RESULT_STEPS = "result_steps"
      static let COUNTERS = "counters"
      static let COUNTED = "counted"
      static let GAME_BYTES = "game_bytes"
      static let GAME_APPLY = "game_apply"
      static let GAME_REMOVE = "game_remove"
   }

   static let TABLE_HEIGHT = 130.0

   /// The open test save, or nil.
   private(set) var save: TestSave?

   private var pocket: String?
   private var slot_row: Int?
   private var item: String?
   private var count = 1

   /// What the rows of the boxes, the nursery and the counters hold; each is used by its own file's part of the page.
   var boxed_form = CreatureForm()
   var held_form = CreatureForm()
   var nursery: String?
   var counter_row: Int?
   var counted = 0
   var game_form: GameForm?

   /// A creature to put somewhere, and the picked row of the table beside it.
   struct CreatureForm
   {
      var row: Int?
      var species: String?
      var level = TestSave.NEW_LEVEL
      var gained = 0
      var hatch = 0
   }

   override var id: String { "test_save" }
   override var title: String { "Test save (Bag)" }

   override func view() -> Node
   {
      let names = save_names
      open_first(of: names)

      return .scroll(.column(
         .row(.choice("Test save", names, save.map { PlainPath.stem($0.document.path) }) { [weak self] in
                 self?.open(named: $0)
              },
              .button("New…") { [weak self] in self?.create() },
              .button("Export…") { [weak self] in self?.export() }
                 .with(tip: "Write the game's save file with this bag and its boxes", enabled: save != nil)),
         bag_group,
         boxes_group,
         .row(counters_group.with(fills: true), nursery_group.with(fills: true)),
         game_group,
         shapes_group,
         problem_line,
         compile_line))
   }

   /// What the battle data refuses in the save.
   private var problem_line: Node
   {
      guard let save else
      {
         return .label("No test save: New… makes one.", .muted)
      }

      do
      {
         let problems = try save.problems()
         return problems.isEmpty ? .label("The save fits the battle data.", .muted)
                                 : .label(problems.joined(separator: "; "), .error)
      }
      catch
      {
         return .label(words(for: error), .error)
      }
   }

   // -- the files -----------------------------------------------------------------------------------------------------

   private var save_names: [String] { TestSave.paths(project).map { PlainPath.stem($0) } }

   /// Keeps the open save while its file is there, else opens the first.
   private func open_first(of names: [String])
   {
      if let save, !names.contains(PlainPath.stem(save.document.path))
      {
         show(nil)
      }

      if save == nil, let first = names.first
      {
         show(try? TestSave.open(project, first))
      }
   }

   private func show(_ opened: TestSave?)
   {
      save = opened
      (slot_row, boxed_form.row, held_form.row, counter_row, game_form) = (nil, nil, nil, nil, nil)
   }

   private func open(named name: String)
   {
      attempt("Open test save") { show(try TestSave.open(project, name)) }
   }

   private func create()
   {
      if let name = ask("New test save")
      {
         attempt("New test save") { show(try TestSave.create(project, name)) }
      }
   }

   private func export()
   {
      guard let save, let path = host.save_file(FileQuestion("Export save image", ["sav"])) else
      {
         return
      }

      attempt("Export save image") { say("wrote \(path) (\(try save.export(to: path)) B)") }
   }

   /// Runs one change of the test save, which is saved at once.
   func change_save(_ label: String, _ work: (TestSave) throws -> Void)
   {
      if let save
      {
         attempt(label) { try save.change(label) { try work(save) } }
      }
   }

   // -- the bag -------------------------------------------------------------------------------------------------------

   private var bag_group: Node
   {
      let pockets = PocketEdits.rows(project)
      pocket = BattlePanel.kept(pocket, in: pockets.map(\.name))
      let row = pockets.first { $0.name == pocket }
      let slots = pocket.flatMap { save?.bag[$0] } ?? []
      let most = max(1, row?.quantity_max ?? PocketEdits.MAX_QUANTITY)
      let items = pocket.flatMap { try? PocketEdits.users(project, $0) } ?? []
      item = BattlePanel.kept(item, in: items)
      count = min(count, most)
      slot_row = slot_row.flatMap { slots.indices.contains($0) ? $0 : nil }

      let table = DataTable([DataTable.Column("Item"), DataTable.Column("Count")],
                            slots.map { [DataTable.Cell($0.item ?? "?"),
                                         DataTable.Cell($0.count.map(String.init) ?? "?")] },
                            selected: slot_row, select: { [weak self] in
                               self?.slot_row = $0
                               self?.refresh()
                            })

      return .group("Bag", .column(
         .row(.choice("Pocket", pockets.map(\.name), pocket) { [weak self] in
                 self?.pocket = $0
                 self?.slot_row = nil
                 self?.refresh()
              },
              .label(row.map { "\(slots.count)/\($0.capacity) slots, up to \($0.quantity_max) each" } ?? "", .muted)),
         Node(.table(table)).with(key: Control.BAG, height: TestSavePanel.TABLE_HEIGHT),
         .row(.choice("Item", items, item) { [weak self] in
                 self?.item = $0
                 self?.refresh()
              },
              .number("Count", count, 1...most) { [weak self] in
                 self?.count = $0
                 self?.refresh()
              }.with(key: Control.COUNT),
              .button("Put") { [weak self] in self?.put() }.with(enabled: save != nil && item != nil),
              .button("Take") { [weak self] in self?.take(slots) }.with(enabled: slot_row != nil))))
   }

   private func put()
   {
      if let item
      {
         change_save("Put items") { try $0.put(item, count) }
      }
   }

   private func take(_ slots: [TestSave.Slot])
   {
      if let row = slot_row, let item = slots[row].item
      {
         change_save("Take items") { try $0.take(item, count) }
      }
   }
}
