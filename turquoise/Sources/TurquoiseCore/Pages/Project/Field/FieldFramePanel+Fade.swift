/// The Fade tab: how the screen fades for warps and scripts.
extension FieldFramePanel
{
   private static let RUNNERS_OWN = "the runner's own (linear)"
   private static let NUMBERS = [
      ("frames", "Frames (linear; 0: the engine's)", 0...FieldFormat.BYTE_MAX, FieldFormat.LINEAR),
      (FieldFormat.DELTA, "Step (stepped, of 16 levels)", 1...FieldFormat.FADE_FULL, FieldFormat.STEPPED),
      ("hold", "Hold the last step (calls)", 0...FieldFormat.BYTE_MAX, FieldFormat.STEPPED)]
   private static let FLAGS = [
      "alternate": "Alternate: the background and sprite palettes take turns, two calls a step",
      "from_shown": "From the shown: a fade-out starts from the coefficient on screen (under a tint)",
      "first_at_once": "First at once: the first call steps without waiting the delay"]

   private func set_style(_ style: String?)
   {
      if data?.child(FieldFormat.FADE)?.text(FieldFormat.STYLE) != style
      {
         change("Fade style") { try FieldSections.set_fade_style($0, style) }
      }
   }

   private func set_value(_ key: String, _ value: Json)
   {
      let missing: Json = value.flag == nil ? 0 : false

      if data?.child(FieldFormat.FADE)?.get(key, missing: missing) != value
      {
         change("Fade \(key)") { try FieldSections.set_fade_value($0, key, value) }
      }
   }

   func fade_view(_ data: JsonObject) -> Node
   {
      let fade = data.child(FieldFormat.FADE)
      let style = fade?.text(FieldFormat.STYLE)
      let styles = [FieldFramePanel.RUNNERS_OWN, FieldFormat.LINEAR, FieldFormat.STEPPED]
      let numbers = FieldFramePanel.NUMBERS.map { key, label, range, its_style in
         let value = fade?.integer(key) ?? range.lowerBound
         return Node.number(label, value, range) { [weak self] in self?.set_value(key, .int($0)) }
            .with(enabled: is_own && style == its_style)
      }
      let flags = FieldFormat.FADE_FLAGS.map { key in
         Node.check(FieldFramePanel.FLAGS[key] ?? key, fade?[key].flag ?? false)
         { [weak self] in
            self?.set_value(key, .bool($0))
         }.with(enabled: is_own && style == FieldFormat.STEPPED)
      }

      return .column([.choice("Style", styles, style ?? styles[0])
                      { [weak self] in
                         self?.set_style($0 == FieldFramePanel.RUNNERS_OWN ? nil : $0)
                      }.with(enabled: is_own)] + numbers + flags +
                     [.label("The style the warps' fade and white transitions use, and the script fade op. A fade " +
                             "stage in the frame steps it; without one the warp steps it. Which warps fade white is " +
                             "the world's: its fade rules (the World page's Field tab).", .muted)])
   }
}
