/// The move flags and the tags, each with its uses (Structure > Flags & Tags).
final class FlagsTagsPanel: StructurePanel
{
   private lazy var move_flags = NameBox(self, .move_flags)
   private lazy var tags = NameBox(self, .tags)

   override var id: String { "flags" }
   override var title: String { "Flags & Tags" }

   override var note: String
   {
      return "A move flag's place is its bit in MoveData::flags; moves tick them on Content > Moves and effect code " +
             "tests them (move.has(contact)). A tag is a bit an owner gives its holder (records' tags, `tags [...]` " +
             "in .ceffect). Type a name to rename it everywhere."
   }

   override func pick(_ entry: String) -> Bool { move_flags.rows.pick(entry) || tags.rows.pick(entry) }

   override func content() -> [Node]
   {
      return [
         .split(is_horizontal: true,
                .group("Move flags", move_flags.view()).with(fills: true),
                .group("Tags", .column(tags.view(), weather)).with(fills: true)).with(fills: true),
      ]
   }

   /// The tag that keeps the weather from acting.
   private var weather: Node
   {
      let current = FlagEdits.weather_suppress_tag(project)
      let names = FlagEdits.names(project, .tags)
      let shown = current.flatMap { names.contains($0) ? $0 : nil }

      return .choice("Weather suppressed by", names, shown, none: Node.NO_CHOICE) {
         [weak self] name in

         self?.set_weather(name, current)
      }.with(tip: "While a battler holding this tag is on the field the weather does not act (a weather-calming " +
                  "passive)")
   }

   private func set_weather(_ name: String?, _ old: String?)
   {
      if name != old
      {
         change("Weather suppress tag") { try FlagEdits.set_weather_suppress_tag(project, name) }
      }
   }
}
