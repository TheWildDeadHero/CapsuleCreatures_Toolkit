/// A handler or a sub of an owner, and its code.
public struct EffectProgram
{
   // Flags of a program.
   public static let YIELDS = 1
   public static let ASKS = 2
   public static let RANDOM = 4

   public let index: Int
   public let owner: Int

   /// What it is, for messages.
   public let label: String

   let node: JsonObject
   let is_sub: Bool

   /// Its hook or phase; nothing for a sub.
   public let hook: String

   var assembler = EffectAssembler()

   public internal(set) var code: [UInt8] = []

   /// The locals it uses itself, the number of its first, and those in use with its subs.
   var own_locals = 0
   var base = 0
   public internal(set) var locals = 0

   /// The deepest stack with its subs.
   public internal(set) var max_stack = 0

   public internal(set) var flags = 0

   /// The most events between two waits.
   public internal(set) var events = 0

   /// Whether it may wait.
   public internal(set) var may_yield = false

   init(_ index: Int, owner: Int, label: String, _ node: JsonObject, is_sub: Bool, hook: String)
   {
      self.index = index
      self.owner = owner
      self.label = label
      self.node = node
      self.is_sub = is_sub
      self.hook = hook
   }

   /// The statements of its body.
   var body: [JsonObject] { node.objects("body") }
}

/// The locals of a program, block by block.
struct EffectLocals
{
   /// A local: its place, the kind of its value and the range it can have.
   struct Local
   {
      let slot: Int
      let kind: String
      var range: ValueRange?
   }

   private var blocks: [[String: Local]] = [[:]]
   private var next = 0

   /// The most places in use at once.
   private(set) var most = 0

   func find(_ name: String) -> Local? { blocks.reversed().lazy.compactMap { $0[name] }.first }

   mutating func reserve(_ count: Int = 1) -> Int
   {
      next += count
      most = max(most, next)
      return next - count
   }

   mutating func add(_ name: String, _ kind: String, _ range: ValueRange?, places: Int) -> Int
   {
      let slot = reserve(places)
      blocks[blocks.count - 1][name] = Local(slot: slot, kind: kind, range: range)
      return slot
   }

   /// Forgets what a local can hold, after it was written.
   mutating func forget_range(of name: String)
   {
      if let index = blocks.lastIndex(where: { $0[name] != nil })
      {
         blocks[index][name]!.range = nil
      }
   }

   mutating func open() -> Int
   {
      blocks.append([:])
      return next
   }

   mutating func close(_ mark: Int)
   {
      blocks.removeLast()
      next = mark
   }
}

/// An owner of effect code while it is compiled.
public struct EffectOwner
{
   // Flags of a handler.
   static let HANDLER_POINT = 1
   static let HANDLER_PER_FOE = 2

   static let ANNOUNCE = 1

   /// A handler: its hook or point, its flags and its program or point handler.
   public struct Handler: Equatable
   {
      public let hook: Int
      public let flags: Int
      public let program: Int

      var is_point: Bool { flags & HANDLER_POINT != 0 }
   }

   let node: JsonObject
   public let kind: String
   public let name: String
   public let id: Int
   public let tags: Int
   public let flags: Int
   public internal(set) var handlers: [Handler] = []
}
