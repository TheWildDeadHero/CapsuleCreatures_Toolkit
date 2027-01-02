/// Lines of a program's output. A view shows it as it grows without reading what it has shown before.
public final class OutputLog
{
   /// Lines kept: the oldest go first.
   private static let LIMIT = 20000

   /// Lines let go of at once, so that not every new line moves all others.
   private static let CHUNK = 1000

   public private(set) var lines: [String] = []

   /// The lines there were before the first one kept.
   public private(set) var dropped = 0

   public init() {}

   /// The number the next line gets: lines count on, also when the log is emptied.
   public var end: Int { dropped + lines.count }

   public func add(_ more: [String])
   {
      lines += more

      if lines.count > OutputLog.LIMIT + OutputLog.CHUNK
      {
         let extra = lines.count - OutputLog.LIMIT
         lines.removeFirst(extra)
         dropped += extra
      }
   }

   public func add(_ line: String) { add([line]) }

   public func clear()
   {
      dropped = end
      lines = []
   }
}
