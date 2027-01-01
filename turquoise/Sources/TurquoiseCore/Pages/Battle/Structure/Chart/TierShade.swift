/// The color of a tier's cells in the editor.
enum TierShade
{
   private static let ZERO = Color8(0xc0, 0xc0, 0xc0)
   private static let KO = Color8(0xf0, 0xa0, 0xf0)

   /// By the steps above x1: x2, x4, and the last for every larger factor.
   private static let ABOVE = [Color8(0xbf, 0xe8, 0xbf), Color8(0x8f, 0xd8, 0x8f), Color8(0x60, 0xc0, 0x60)]

   /// By the steps below x1: x0.5, x0.25, and the last for every smaller factor.
   private static let BELOW = [Color8(0xf0, 0xd0, 0xc0), Color8(0xe8, 0xb0, 0xa0), Color8(0xd8, 0x90, 0x80)]

   /// A tier's own color, else one for its kind and factor; nil for x1 and where there is no tier.
   static func color(_ tier: ChartEdits.TierRow?) -> Color8?
   {
      guard let tier else
      {
         return nil
      }

      if let own = tier.shade
      {
         return Color8(manifest: .string(own))
      }

      guard tier.kind == ChartEdits.SCALE else
      {
         return tier.kind == TypeChart.TIER_KINDS.last ? KO : ZERO
      }

      guard let factor = tier.factor, factor != 1 else
      {
         return nil
      }

      // A factor that is no power of two counts as one step.
      let steps = tier.exponent.map(abs) ?? 1
      let shades = factor > 1 ? ABOVE : BELOW
      return shades[max(1, min(steps, shades.count)) - 1]
   }
}
