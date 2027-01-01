/// The draw that gives creatures without an owner their held items (Structure > Unowned held items).
final class UnownedRollPanel: StructurePanel
{
   /// The keys of the page's controls.
   enum Key
   {
      static let DRAW = "draw"
   }

   /// The draw's size before the data gives one: a percentage.
   private static let START_SIZE = 100

   override var id: String { "unowned_roll" }
   override var title: String { "Unowned held items" }

   override var note: String
   {
      return "When a battle starts, every battler of an unowned party that holds no item draws once against its " +
             "species' unowned held items (Content > Species: Unowned items): the draw falls into an item's share, " +
             "in the list's order, or into the share of no item. The draw's outcomes are by default the least common " +
             "multiple of the chances; give a size when the game rolls a fixed number (100, 256) that every chance " +
             "divides."
   }

   override func content() -> [Node]
   {
      let roll = UnownedItemEdits.roll(project)
      let is_default = roll.out_of.is_null
      let size = roll.out_of.integer ?? UnownedItemEdits.table(project)?.out_of ?? UnownedRollPanel.START_SIZE
      let lines = UnownedItemEdits.draw_lines(project).map { Node.label($0) }

      return [
         .row(.number("Draw size (out_of)", size, 1...UnownedItemEdits.MAX_OUT_OF) { [weak self] in self?.set_size($0) }
                 .with(enabled: !is_default),
              .check("Default (the chances' least common multiple)", is_default) { [weak self] is_on in
                 self?.set_size(is_on ? nil : size)
              }),
         .choice("No item's share", UnownedItemEdits.EMPTY_PLACES, roll.empty.words) { [weak self] in
            self?.set_empty($0)
         },
         .label("The draw:", .heading),
         .scroll(.column(lines)).with(key: Key.DRAW, fills: true),
      ]
   }

   private func set_size(_ size: Int?)
   {
      change("Unowned item draw size") { _ = try UnownedItemEdits.set_roll(project, out_of: size) }
   }

   private func set_empty(_ place: String)
   {
      let size = UnownedItemEdits.roll(project).out_of.integer

      change("Unowned item draw empty share")
      {
         _ = try UnownedItemEdits.set_roll(project, out_of: size, empty: place)
      }
   }
}
