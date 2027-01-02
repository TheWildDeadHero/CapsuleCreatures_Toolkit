import CoreGraphics

/// Distances between controls, in points.
enum Spacing
{
   static let TINY: CGFloat = 3
   static let SMALL: CGFloat = 6
   static let MEDIUM: CGFloat = 10
   static let LARGE: CGFloat = 12

   /// Size of a list, a table or an editor that is offered none. Otherwise it takes what it is offered: it scrolls.
   static let LIST = CGSize(width: 240, height: 160)
}
