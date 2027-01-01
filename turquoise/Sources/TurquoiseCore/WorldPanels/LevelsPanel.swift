/// The world's 16 elevation levels.
final class LevelsPanel: WorldPanel
{
   static let TABLE = "levels"

   private static let NUMBER_WIDTH = 40.0
   private static let NAME_WIDTH = 140.0
   private static let CHOICE_WIDTH = 110.0

   /// The columns that can be changed.
   private enum Column: Int
   {
      case name = 1, meets, on_arrive = 4, priority
   }

   private var selected: Int?

   override func view() -> Node
   {
      let data = world.file.data
      let is_default = LevelEdits.are_default(data)
      let style: TextStyle = is_default ? .muted : .normal

      let rows = LevelEdits.rows(data).enumerated().map { index, level in
         [String(index), level.name, level.meets.text ?? JsonText.format_flat(level.meets),
          level.met.map(String.init).joined(separator: ", "), level.on_arrive, String(level.priority)]
            .map { DataTable.Cell($0, style) }
      }

      let table = DataTable(
         [.init("#", width: LevelsPanel.NUMBER_WIDTH), .init("Name", .text, width: LevelsPanel.NAME_WIDTH),
          .init("Meets (as written)", .text), .init("Meets"),
          .init("On arrive", .choice(LevelEdits.ARRIVE_WORDS), width: LevelsPanel.CHOICE_WIDTH),
          .init("Sprite priority", .choice((0...MapFormat.MAX_PRIORITY).map(String.init)),
                width: LevelsPanel.CHOICE_WIDTH)],
         rows, selected: selected, select: { [weak self] in
            self?.selected = $0
            self?.refresh()
         }, commit: { [weak self] in self?.set($0, column: $1, $2) })

      return Node.column(
         .label("A cell's elevation is one of 16 levels. Movers on two levels meet when either level names the other " +
                "(\"all\": every level; \"same\": only itself; or a list such as 1, bridge). Arriving on a \"keep\" " +
                "level keeps the mover's own level (bridges).", .muted),
         .label(is_default ? "The engine's default rule (the world has no levels of its own)." : "The world's own " +
                                                                                                 "levels."),
         Node(.table(table)).with(key: LevelsPanel.TABLE, fills: true),
         .row(.button("Engine default") { [weak self] in
            self?.change("Default levels") { $0.remove(LevelEdits.KEY) }
         }.with(tip: "The engine's default rule (0 meets all, 15 meets all and keeps, the rest themselves)",
                enabled: !is_default)),
         LevelEdits.problem(data).map { .label($0, .error) }).with(fills: true)
   }

   private func set(_ level: Int, column: Int, _ text: String)
   {
      switch Column(rawValue: column)
      {
         case .name:
            change("Rename level") { try LevelEdits.rename($0, level, to: text) }

         case .meets:
            change("Level") { try LevelEdits.set($0, level, "meets", LevelEdits.meets(text)) }

         case .on_arrive:
            change("Level") { try LevelEdits.set($0, level, "on_arrive", .string(text)) }

         case .priority:
            change("Level") { try LevelEdits.set($0, level, "priority", .optional(Int(text))) }

         case nil:
            break
      }
   }
}
