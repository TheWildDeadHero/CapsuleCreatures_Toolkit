/// A place in a JSON value's tree. A long list or object is shown in groups.
struct JsonNode
{
   /// Entries of a list or an object shown as one group.
   private static let GROUP = 200

   /// Most characters of a value on its line.
   private static let WIDTH = 80
   private static let MORE = "…"

   private let value: Json

   /// The entries of the value this group holds; nil: it is no group.
   private let range: Range<Int>?

   init(_ value: Json)
   {
      self.init(value, nil)
   }

   private init(_ value: Json, _ range: Range<Int>?)
   {
      self.value = value
      self.range = range
   }

   private var count: Int { value.array?.count ?? value.object?.count ?? 0 }

   var has_children: Bool { count > 0 }

   /// The entries below it with their names.
   var children: [(name: String, node: JsonNode)]
   {
      if range == nil, count > JsonNode.GROUP
      {
         return stride(from: 0, to: count, by: JsonNode.GROUP).map { start in
            let end = min(start + JsonNode.GROUP, count)
            let name = value.array == nil ? "\(start)-\(end - 1) (keys)" : "[\(start)-\(end - 1)]"
            return (name, JsonNode(value, start..<end))
         }
      }

      let shown = range ?? 0..<count

      if let items = value.array?.items
      {
         return shown.map { ("[\($0)]", JsonNode(items[$0])) }
      }

      let entries = (value.object?.entries).map(Array.init) ?? []
      return shown.map { (entries[$0].0, JsonNode(entries[$0].1)) }
   }

   /// What it is, on one line.
   var summary: String
   {
      if let range
      {
         return "(\(range.count) of \(count))"
      }

      if value.object != nil
      {
         return "{\(count) keys}"
      }

      if value.array != nil
      {
         return "[\(count) items]"
      }

      let text = JsonText.format_flat(value)
      let points = text.unicodeScalars
      return points.count <= JsonNode.WIDTH
             ? text : String(String.UnicodeScalarView(points.prefix(JsonNode.WIDTH - 1))) + JsonNode.MORE
   }
}
