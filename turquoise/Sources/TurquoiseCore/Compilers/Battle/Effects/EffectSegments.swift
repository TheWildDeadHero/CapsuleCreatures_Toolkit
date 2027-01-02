/// The most events code may queue, cut at the places where it waits. Nil is a way that does not exist.
struct EffectSegments
{
   /// A way that never waits.
   var through: Int? = 0

   /// Up to the first wait, between two waits, and after the last.
   var first: Int?
   var inner: Int?
   var last: Int?

   /// A wait.
   static let WAIT = EffectSegments(through: nil, first: 0, inner: nil, last: 0)

   var worst: Int { max(EffectSegments.most(through, first, inner, last) ?? 0, 0) }

   private static func most(_ values: Int?...) -> Int? { values.compactMap { $0 }.max() }

   private static func sum(_ a: Int?, _ b: Int?) -> Int?
   {
      guard let a, let b else
      {
         return nil
      }

      return a + b
   }

   /// This code, then other code.
   func then(_ next: EffectSegments) -> EffectSegments
   {
      typealias Segments = EffectSegments
      return EffectSegments(through: Segments.sum(through, next.through),
                            first: Segments.most(first, Segments.sum(through, next.first)),
                            inner: Segments.most(inner, next.inner, Segments.sum(last, next.first)),
                            last: Segments.most(next.last, Segments.sum(last, next.through)))
   }

   /// This code or other code.
   func or(_ other: EffectSegments) -> EffectSegments
   {
      typealias Segments = EffectSegments
      return EffectSegments(through: Segments.most(through, other.through), first: Segments.most(first, other.first),
                            inner: Segments.most(inner, other.inner), last: Segments.most(last, other.last))
   }

   /// This code none to several times.
   func repeated(_ count: Int) -> EffectSegments
   {
      return EffectSegments().or((0..<count).reduce(EffectSegments()) { found, _ in found.then(self) })
   }
}
