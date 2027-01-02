/// Divides a space over panes beside (or below) each other. Lengths are in points, without the lines between the panes.
public enum SplitSizes
{
   public struct Pane
   {
      /// The length it starts with, or nil for a part of what is left over.
      public let wanted: Double?

      /// What it keeps when the space is small.
      public let least: Double

      /// Whether it takes what the others leave.
      public let stretches: Bool

      public init(wanted: Double?, least: Double, stretches: Bool)
      {
         self.wanted = wanted
         self.least = min(least, wanted ?? least)
         self.stretches = stretches || wanted == nil
      }
   }

   /// The length of each pane. They fill the space: panes that stretch share what the others leave, in proportion to
   /// their wanted lengths; when it is too little for them the others become smaller, down to their least lengths.
   public static func sizes(of panes: [Pane], in space: Double) -> [Double]
   {
      let least = panes.map(\.least)
      let needed = least.reduce(0, +)

      guard space > needed, needed > 0 else
      {
         return least.map { needed > 0 ? $0 * max(space, 0) / needed : 0 }
      }

      // Where nothing stretches, everything does.
      let has_stretching = panes.contains { $0.stretches }
      let stretching = panes.indices.filter { panes[$0].stretches || !has_stretching }
      let fixed = panes.indices.filter { !stretching.contains($0) }
      var sizes = zip(panes, least).map { $0.wanted ?? $1 }

      let kept = stretching.map { least[$0] }.reduce(0, +)
      let missing = max(fixed.map { sizes[$0] }.reduce(0, +) + kept - space, 0)
      let spare = fixed.map { sizes[$0] - least[$0] }.reduce(0, +)

      for index in fixed where spare > 0
      {
         sizes[index] -= missing * (sizes[index] - least[index]) / spare
      }

      share(space - fixed.map { sizes[$0] }.reduce(0, +), over: stretching, panes, &sizes)
      return sizes
   }

   /// The lengths after the line behind a pane was dragged: what one of its neighbours gains, the other loses.
   public static func dragged(_ sizes: [Double], _ panes: [Pane], line: Int, by distance: Double) -> [Double]
   {
      guard sizes.indices.contains(line), sizes.indices.contains(line + 1) else
      {
         return sizes
      }

      // A pane that is smaller than its least length already can't shrink, but may grow.
      let back = max(sizes[line] - panes[line].least, 0)
      let ahead = max(sizes[line + 1] - panes[line + 1].least, 0)
      let moved = min(max(distance, -back), ahead)
      var made = sizes
      made[line] += moved
      made[line + 1] -= moved
      return made
   }

   /// Divides a length over some panes in proportion to what they want, and gives none less than its least length.
   private static func share(_ length: Double, over stretching: [Int], _ panes: [Pane], _ sizes: inout [Double])
   {
      let given = stretching.compactMap { panes[$0].wanted }
      let usual = given.isEmpty ? 1 : given.reduce(0, +) / Double(given.count)
      let weight = { (index: Int) in max(panes[index].wanted ?? usual, 1) }
      var (open, left) = (stretching, length)

      while !open.isEmpty
      {
         let total = open.map(weight).reduce(0, +)
         let small = open.filter { left * weight($0) / total < panes[$0].least }

         guard !small.isEmpty else
         {
            open.forEach { sizes[$0] = left * weight($0) / total }
            return
         }

         small.forEach { sizes[$0] = panes[$0].least }
         left -= small.map { panes[$0].least }.reduce(0, +)
         open.removeAll(where: small.contains)
      }
   }
}
