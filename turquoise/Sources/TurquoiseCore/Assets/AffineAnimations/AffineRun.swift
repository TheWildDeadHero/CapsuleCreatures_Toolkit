/// Runs an affine animation step by step, exactly as the engine does. The first step is the sprite's first frame.
struct AffineRun
{
   /// What is there after a step.
   struct Step
   {
      /// The step, from 1.
      let number: Int

      /// The command it is at, the frames it still takes and the repeats still to do.
      fileprivate(set) var command = 0
      fileprivate(set) var frames_left = 0
      fileprivate(set) var repeats = 0
      fileprivate(set) var x_scale: Int
      fileprivate(set) var y_scale: Int

      /// 65536 is a full turn.
      fileprivate(set) var rotation = 0
      fileprivate(set) var matrix: AffineMatrix
      fileprivate(set) var has_ended = false

      /// Why the engine could not go on from here, or empty.
      fileprivate(set) var problem = ""

      /// The step after this one, before anything happens.
      fileprivate func next() -> Step
      {
         var next = Step(number: number + 1, x_scale: x_scale, y_scale: y_scale, matrix: matrix)
         (next.command, next.frames_left, next.repeats, next.rotation) = (command, frames_left, repeats, rotation)
         (next.has_ended, next.problem) = (has_ended, problem)
         return next
      }
   }

   /// What stops a run.
   private enum Stop: Error
   {
      case past_end(Int)
      case endless
   }

   /// Commands followed within one step before it counts as endless.
   private static let MAX_CHAIN = 256
   private static let INDEX_MASK = 0xFF

   private let commands: [AffineCommand]
   private let numbers: AffineNumbers
   private var state: Step
   private var is_beginning = true

   private init(_ commands: [AffineCommand], _ numbers: AffineNumbers)
   {
      let one = numbers.scale_one
      (self.commands, self.numbers) = (commands, numbers)
      state = Step(number: 0, x_scale: one, y_scale: one, matrix: numbers.matrix(one, one, 0))
   }

   /// The states a list of commands goes through.
   static func steps(_ commands: [Json], count: Int, _ numbers: AffineNumbers) throws -> [Step]
   {
      let read = try commands.map { try AffineCommand($0, numbers) }

      guard !read.isEmpty else
      {
         throw DocumentError("the animation has no commands")
      }

      var run = AffineRun(read, numbers)
      return (0..<count).map { _ in run.step() }
   }

   private mutating func step() -> Step
   {
      state = state.next()

      if state.problem.isEmpty
      {
         do
         {
            try is_beginning ? begin() : go_on()
         }
         catch Stop.past_end(let index)
         {
            state.problem = "command \(index) is past the animation's \(commands.count) commands"
         }
         catch
         {
            state.problem = "the loop never reaches a frame (the engine would not return from this step)"
         }
      }

      return state
   }

   /// A command by its number, which the engine keeps in a byte.
   private func command(at index: Int) throws -> AffineCommand
   {
      let kept = index & AffineRun.INDEX_MASK

      guard kept < commands.count else
      {
         throw Stop.past_end(kept)
      }

      return commands[kept]
   }

   /// Adds a frame's changes and makes the matrix.
   private mutating func add(_ command: AffineCommand)
   {
      state.x_scale = AffineNumbers.word(state.x_scale + command.a)
      state.y_scale = AffineNumbers.word(state.y_scale + command.b)

      // Only the rotation's upper byte is kept.
      let turned = (state.rotation >> AffineNumbers.ROTATION_SHIFT) + command.rotation
      state.rotation = (turned << AffineNumbers.ROTATION_SHIFT) & AffineNumbers.TURN_MASK
      state.matrix = numbers.matrix(state.x_scale, state.y_scale, state.rotation)
   }

   /// Starts a command as a frame: without a duration its values are set, not added.
   private mutating func apply(_ command: AffineCommand)
   {
      if command.duration != 0
      {
         add(command)
         state.frames_left = command.duration - 1
         return
      }

      (state.x_scale, state.y_scale) = (command.a, command.b)
      state.rotation = command.rotation << AffineNumbers.ROTATION_SHIFT
      add(AffineCommand(0))
      state.frames_left = 0
   }

   private mutating func begin() throws
   {
      let first = try command(at: 0)

      if first.a != numbers.end
      {
         is_beginning = false
         apply(first)
      }
   }

   /// Goes back to the command before the loop's first, while there are repeats left.
   private mutating func return_to_loop_start() throws
   {
      guard state.repeats != 0 else
      {
         return
      }

      func back() { state.command = (state.command - 1) & AffineRun.INDEX_MASK }

      back()

      while state.command != 0, try command(at: state.command - 1).a != numbers.loop
      {
         back()
      }

      back()
   }

   private mutating func go_on() throws
   {
      if state.frames_left != 0
      {
         state.frames_left -= 1
         add(try command(at: state.command))
         return
      }

      for _ in 0..<AffineRun.MAX_CHAIN
      {
         state.command = (state.command + 1) & AffineRun.INDEX_MASK
         let next = try command(at: state.command)

         switch next.a
         {
            case numbers.loop:
               state.repeats = state.repeats != 0 ? state.repeats - 1 : next.b
               try return_to_loop_start()

            case numbers.jump:
               state.command = next.b
               return apply(try command(at: state.command))

            case numbers.end:
               state.has_ended = true
               state.command = (state.command - 1) & AffineRun.INDEX_MASK
               return add(AffineCommand(0))

            default:
               return apply(next)
         }
      }

      throw Stop.endless
   }
}
