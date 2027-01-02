/// Content > Types: the types and their chart. A click on a cell of the chart takes the pair's next tier, a right
/// click the one before.
final class TypesPanel: EntryPanel
{
   enum Control
   {
      static let CHART = "type_chart"
   }

   private static let COLOR_KEY = "color"
   private static let NOTE = "Type chart: rows attack, columns defend; a cell shows its tier (blank: the default). " +
                             "Click steps to the next tier, right click goes back (tiers: Structure > Tiers & Chart)."
   private static let CHART_HEIGHT = 420.0

   /// The pair under the pointer.
   private var hovered: (attacker: String, defender: String)?

   override var id: String { "types" }
   override var kind: String { "types" }

   override func form(_ entry: JsonObject) -> Node
   {
      let chart = TypeChartPicture(project)
      var picture = PixelPicture(chart.image, zoom: TypeChartPicture.ZOOM)
      picture.on_event = { [weak self] in self?.handle($0, chart) }

      let hint = hovered.map { pair in
         let tier = ChartEdits.matchup(project, pair.attacker, pair.defender).words
         return "\(pair.attacker) attacking \(pair.defender): \(tier)"
      }

      return .column(
         .number("Color index", entry.integer(TypesPanel.COLOR_KEY) ?? 0, 0...BattleChecks.U8_MAX) { [weak self] in
            self?.set_field(TypesPanel.COLOR_KEY, .int($0))
         },
         .label(TypesPanel.NOTE, .muted),
         .scroll(Node(.picture(picture)).with(key: Control.CHART)).with(height: TypesPanel.CHART_HEIGHT),
         .label(hint ?? " ", .mono))
   }

   private func handle(_ event: PixelPicture.Event, _ chart: TypeChartPicture)
   {
      switch event
      {
         case .press(let button, let x, let y):
            if let pair = chart.pair(x: x, y: y)
            {
               step(pair, by: button == .left ? 1 : -1)
            }

         case .hover(let x, let y):
            hover(chart.pair(x: x, y: y))

         case .leave:
            hover(nil)

         default:
            break
      }
   }

   private func hover(_ pair: (attacker: String, defender: String)?)
   {
      if pair?.attacker != hovered?.attacker || pair?.defender != hovered?.defender
      {
         hovered = pair
         refresh()
      }
   }

   private func step(_ pair: (attacker: String, defender: String), by delta: Int)
   {
      guard !ChartEdits.tier_names(project).isEmpty else
      {
         return
      }

      change("Type chart")
      {
         let next = try ChartEdits.step_tier(project, pair.attacker, pair.defender, by: delta)
         try ChartEdits.set_matchup(project, pair.attacker, pair.defender, .string(next))
      }
   }
}
