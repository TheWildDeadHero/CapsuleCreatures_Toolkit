/// Paints encounter cells, and marks them by the slot whose tables they roll.
final class EncounterTool: MapExtra
{
   private static let PAINT = "Paint encounters in slot"
   private static let CLEAR = "Take encounters off"

   private static let OPACITY = 120.0 / 255
   private static let EMPTY_OPACITY = 150.0 / 255

   /// The color of a slot in which a step rolls nothing.
   private static let EMPTY_COLOR = Color8(230, 40, 40)

   /// From one slot's hue to the next one's, part of the circle (the golden ratio's): neighbours look far apart.
   private static let HUE_STEP = 0.381966
   private static let SATURATION = 0.75
   private static let BRIGHTNESS = 0.95
   private static let HEX = 16

   let id = "encounters"
   let title = "Encounters"
   let tip = "Paint encounter cells in the chosen slot (each slot rolls its own tables: the Encounters tab), or take " +
             "encounters off. Drag for a line, with Shift for a rectangle. The marks show each cell's slot, red where " +
             "a step rolls nothing"
   let takes_drags = true

   private(set) var slot = 0
   private(set) var paints = true

   func settings(_ changed: @escaping () -> Void) -> Node
   {
      return .row(
         .choice("Drag", [EncounterTool.PAINT, EncounterTool.CLEAR], paints ? EncounterTool.PAINT : EncounterTool.CLEAR) {
            [weak self] in
            self?.paints = $0 == EncounterTool.PAINT
            changed()
         },
         .number("Slot", slot, EncounterEdits.SLOTS) { [weak self] in
            self?.slot = $0
            changed()
         }.with(tip: "Which of the map's encounter tables these cells use", enabled: paints))
   }

   func apply(_ cells: [Cell], _ session: MapSession)
   {
      let painted = cells.filter { cell in session.map.flatMap { MapCells.attribute($0, cell) } != nil }

      guard !painted.isEmpty else
      {
         session.on_status("Encounters go on painted cells: paint a metatile there first")
         return
      }

      session.edit_map(paints ? "Encounters (slot \(slot))" : "No encounters")
      { map in
         for cell in painted
         {
            try MapCells.set_attribute(map, cell, .encounter, paints ? 1 : 0)
            try MapCells.set_attribute(map, cell, .slot, paints ? slot : 0)
         }
      }
   }

   /// A slot's color: its hue at a fixed saturation and brightness.
   static func color(of slot: Int) -> Color8
   {
      let sectors = 6.0
      let hue = (Double(slot) * HUE_STEP).truncatingRemainder(dividingBy: 1) * sectors
      let part = hue - hue.rounded(.down)
      let low = BRIGHTNESS * (1 - SATURATION)
      let falling = BRIGHTNESS * (1 - SATURATION * part)
      let rising = BRIGHTNESS * (1 - SATURATION * (1 - part))

      // The sixths of the circle, from red over green and blue back to red.
      let channels = [[BRIGHTNESS, rising, low], [falling, BRIGHTNESS, low], [low, BRIGHTNESS, rising],
                      [low, falling, BRIGHTNESS], [rising, low, BRIGHTNESS], [BRIGHTNESS, low, falling]][Int(hue)]
      let bytes = channels.map { UInt8($0 * Double(UInt8.max)) }
      return Color8(bytes[0], bytes[1], bytes[2])
   }

   func marks(_ session: MapSession) -> [Cell: MapMark]
   {
      guard let map = session.map, let name = session.map_name else
      {
         return [:]
      }

      let rolling = EncounterEdits.rolling_slots(session.world, name)
      var marks: [Cell: MapMark] = [:]

      for (slot, cells) in EncounterEdits.cells(map)
      {
         let text = String(slot, radix: EncounterTool.HEX, uppercase: true)
         let mark = rolling.contains(slot)
            ? MapMark(EncounterTool.color(of: slot), opacity: EncounterTool.OPACITY, text)
            : MapMark(EncounterTool.EMPTY_COLOR, opacity: EncounterTool.EMPTY_OPACITY, text)
         cells.forEach { marks[$0] = mark }
      }

      return marks
   }

   func describe(_ cell: Cell, _ session: MapSession) -> String?
   {
      guard let map = session.map, let name = session.map_name,
            let slot = EncounterEdits.slot(of: MapCells.attribute(map, cell)) else
      {
         return nil
      }

      return EncounterEdits.describe(session.world, name, slot: slot)
   }
}
