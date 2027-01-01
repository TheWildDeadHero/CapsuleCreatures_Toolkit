/// What happens at a time of a track. The order of these values decides which of two comes first.
enum MidiKind: Int
{
   case silent = 0x00
   case end_of_tie = 0x01
   case label = 0x11
   case loop_end = 0x12
   case loop_end_begin = 0x13
   case loop_begin = 0x14
   case old_measure = 0x15
   case measure_mark = 0x16
   case pattern = 0x17
   case measure = 0x18
   case tempo = 0x19
   case program = 0x21
   case controller = 0x22
   case bend = 0x23
   case note = 0x40
   case time_split = 0xFE
   case end = 0xFF
}

/// One event of a track. Its time is a place in the song first, and becomes the wait after it later. What the two
/// values are depends on the kind: velocity and length, controller and value, number of a label, tempo.
struct MidiEvent: Equatable
{
   var time: Int
   var kind = MidiKind.silent
   var note = 0
   var first = 0
   var second = 0

   /// Whether this ends a part that may repeat.
   var is_boundary: Bool { kind == .end || kind.rawValue <= MidiKind.pattern.rawValue }

   /// What events are ordered by: the time, the kind, and the key.
   var order: (Int, Int, Int)
   {
      return (time, kind.rawValue + (kind == .note ? note : 0), kind == .end_of_tie ? note : 0)
   }

   /// Whether this comes before another event.
   func is_before(_ other: MidiEvent) -> Bool { order < other.order }
}
