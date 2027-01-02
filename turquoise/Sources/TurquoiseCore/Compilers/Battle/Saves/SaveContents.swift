/// What a save made here holds: a bag, boxes, nurseries and counters of the scripts. Its party is empty and its other
/// variables are 0.
struct SaveContents
{
   /// A creature in a nursery.
   struct Stay
   {
      let level: Int

      /// The experience it gained there.
      let gained: Int
      let record: [UInt8]
   }

   struct Nursery
   {
      var slots: [Int: Stay] = [:]

      /// The creature or egg that waits to be taken.
      var result: [UInt8]?
   }

   /// The items by pocket, each with its place among the items.
   var bag: [Int: [(item: Int, count: Int)]] = [:]

   var boxes: [Int: [UInt8]] = [:]
   var current_box = 0
   var nurseries: [Int: Nursery] = [:]
   var variables: OrderedMap<String, Int> = OrderedMap()
}
