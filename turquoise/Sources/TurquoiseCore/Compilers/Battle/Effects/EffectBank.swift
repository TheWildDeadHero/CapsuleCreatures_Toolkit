/// The compiled effect code of a battle: its programs, handlers and owners, as the engine keeps them (the engine's
/// tools/effect_compiler.py, Bank).
public struct EffectBank
{
   /// A program's place in the code and what it needs.
   public struct Program: Equatable
   {
      public let offset: Int
      public let length: Int
      public let max_stack: Int
      public let locals: Int
      public let flags: Int
      public let events: Int
   }

   /// An owner: the hooks and points it handles as bits, and where its handlers are.
   public struct Owner: Equatable
   {
      public let hook_mask: Int
      public let point_mask: Int
      public let id: Int
      public let first_handler: Int
      public let tags: Int
      public let count: Int
      public let kind: Int
      public let flags: Int
   }

   public private(set) var code: [UInt8] = []
   public private(set) var programs: [Program] = []
   public private(set) var labels: [String] = []
   public private(set) var handlers: [EffectOwner.Handler] = []
   public private(set) var owners: [Owner] = []

   init(_ compiler: EffectCompiler)
   {
      for program in compiler.programs
      {
         programs.append(Program(offset: code.count, length: program.code.count, max_stack: program.max_stack,
                                 locals: program.locals, flags: program.flags,
                                 events: min(program.events, EffectLanguage.MAX_EVENTS_FIELD)))
         labels.append(program.label)
         code += program.code
      }

      let kinds = EffectLanguage.OWNER_KINDS.keys

      for owner in compiler.owners
      {
         let mask = { (is_point: Bool) in
            owner.handlers.filter { $0.is_point == is_point }.reduce(0) { $0 | 1 << $1.hook }
         }
         owners.append(Owner(hook_mask: mask(false), point_mask: mask(true), id: owner.id,
                             first_handler: handlers.count, tags: owner.tags, count: owner.handlers.count,
                             kind: kinds.firstIndex(of: owner.kind)!, flags: owner.flags))
         handlers += owner.handlers
      }
   }

   /// The hooks an owner has handlers for.
   func hooks(of owner: Int) -> Set<String>
   {
      let mask = owners[owner].hook_mask
      return Set(EffectHooks.ALL.enumerated().filter { mask >> $0.offset & 1 == 1 }.map(\.element.name))
   }
}
