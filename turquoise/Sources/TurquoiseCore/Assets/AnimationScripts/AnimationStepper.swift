/// How long what an animation script makes stays: the game's code decides that, so it is a setting here.
struct AnimationLifetime: Equatable
{
   static let DEFAULT_FRAMES = 30

   var frames = DEFAULT_FRAMES

   /// The argument that holds the frames instead, and what is added to it.
   var argument: Int?
   var offset = 0

   /// The frames of something made with some arguments.
   func frames(_ arguments: [Int]) -> Int
   {
      return max(1, argument.flatMap { arguments.indices.contains($0) ? arguments[$0] + offset : nil } ?? frames)
   }

   /// The lifetimes of the engine's sample. Its sprites count an argument down from the frame that makes them; its
   /// flash goes up and down once.
   static let SAMPLE = ["ball": counted, "ghost": counted, "orbit": counted, "flash": AnimationLifetime(frames: 66)]
   private static let counted = AnimationLifetime(argument: 2, offset: -1)
}

/// Runs a script of a bank frame by frame, as the engine's player does.
struct AnimationStepper
{
   /// A row of the timeline.
   enum Lane: String, CaseIterable
   {
      case sprites, tasks, sound, bg, control, game
   }

   /// A sprite or a task a script made.
   struct Visual: Equatable
   {
      let lane: Lane
      let name: String

      /// The frame that made it.
      let made: Int

      /// The frame it ends in, or nil when it is still there at the end.
      var finished: Int?

      /// The command that made it.
      let address: Int
   }

   /// A command that was run.
   struct Event: Equatable
   {
      let frame: Int
      let lane: Lane
      let address: Int
      let name: String
      let operands: String

      /// What came of it, when that is more than being run.
      let note: String
   }

   /// The player after a frame; frame 0 is before the first.
   struct State: Equatable
   {
      var frame = 0

      /// Where the next command is.
      var next = 0

      /// Whether it only counts frames.
      var is_waiting = false
      var frames_to_wait = 0
      var is_active = false
      var arguments = Array(repeating: 0, count: AnimationOperation.MAX_ARGUMENTS)

      /// Where calls return to, the innermost last.
      var calls: [Int] = []
      var visuals = 0
      var sound_tasks = 0

      /// The commands run in the frame.
      var ran: [Int] = []

      /// What stopped it, or empty.
      var error = ""
   }

   /// What the player leaves to the game.
   struct Settings: Equatable
   {
      static let DEFAULT_LIMIT = 600

      var lifetimes: [String: AnimationLifetime] = [:]
      var default_lifetime = AnimationLifetime()

      /// The frames a sound keeps scripts waiting.
      var sound_frames = 0

      /// The most frames run.
      var limit = DEFAULT_LIMIT
   }

   private enum Failure
   {
      static let OPERAND = "bad operand"
      static let OPERATION = "bad opcode"
      static let SCRIPT = "bad script"
      static let CALLS = "call depth"
      static let RUNAWAY = "runaway"
      static let LIMIT = "still running at the frame limit"
   }

   private static let MAX_CALLS = 4
   private static let MAX_COMMANDS = 1024
   private static let LAYERS = 4
   private static let BLEND_MODES = 4

   /// The shortest wait, which a delay of 0 is, too.
   private static let SHORTEST_WAIT = -1

   /// Frames until the next command besides those of a delay: one ends the wait, the next runs commands again.
   private static let DELAY_EXTRA = 2

   private let bank: AnimationBank
   private let settings: Settings
   private var player = State()

   /// The frame from which on no sound is heard.
   private var sound_end = 0
   private var commands: [Int: AnimationBank.Command] = [:]

   private(set) var states: [State] = []
   private(set) var events: [Event] = []
   private(set) var visuals: [Visual] = []

   /// Runs a script to its end or to the limit.
   init(_ bank: AnimationBank, script: Int, _ settings: Settings = Settings())
   {
      (self.bank, self.settings) = (bank, settings)

      if bank.scripts.indices.contains(script)
      {
         (player.next, player.is_active) = (bank.scripts[script].address, true)
      }
      else
      {
         player.error = Failure.SCRIPT
      }

      states.append(player)

      while player.is_active, player.frame < settings.limit
      {
         step()
      }

      if player.is_active
      {
         states[states.count - 1].error = Failure.LIMIT
      }

      for i in visuals.indices where visuals[i].finished.map({ $0 > player.frame }) == true
      {
         visuals[i].finished = nil
      }
   }

   /// What is there after a frame.
   func alive(at frame: Int) -> [Visual]
   {
      return visuals.filter { $0.made <= frame && ($0.finished.map { $0 > frame } ?? true) }
   }

   /// The lane of a command.
   static func lane(_ command: AnimationBank.Command) -> Lane
   {
      guard command.number < AnimationOperation.FIRST_GAME else
      {
         return .game
      }

      switch command.name
      {
         case "create_sprite": return .sprites
         case "create_task": return .tasks
         case "create_sound_task", "play_se", "wait_sound": return .sound
         case "load_gfx", "unload_gfx", "set_blend", "blend_off", "bg_show", "bg_scroll": return .bg
         default: return .control
      }
   }

   // -- frames -------------------------------------------------------------------------------------------------------

   private mutating func step()
   {
      player.frame += 1
      player.ran = []
      run_frame()

      for visual in visuals where visual.finished == player.frame
      {
         if visual.lane == .sound
         {
            player.sound_tasks = max(0, player.sound_tasks - 1)
         }
         else
         {
            player.visuals = max(0, player.visuals - 1)
         }
      }

      states.append(player)
   }

   private mutating func run_frame()
   {
      if player.is_waiting
      {
         // The frame that ends the wait runs no command yet.
         player.is_waiting = player.frames_to_wait > 0
         player.frames_to_wait = max(0, player.frames_to_wait - 1)
         return
      }

      var count = 0

      repeat
      {
         count += 1

         guard count <= AnimationStepper.MAX_COMMANDS else
         {
            return fail(Failure.RUNAWAY, at: player.next)
         }

         if let command = command(at: player.next)
         {
            player.ran.append(command.address)
            run(command)
         }
      }
      while player.frames_to_wait == 0 && player.is_active
   }

   private mutating func fail(_ error: String, at address: Int)
   {
      (player.error, player.is_active, player.next) = (error, false, address)
   }

   private mutating func command(at address: Int) -> AnimationBank.Command?
   {
      if let known = commands[address]
      {
         return known
      }

      guard address < bank.code.count else
      {
         fail(Failure.OPERAND, at: address)
         return nil
      }

      guard bank.operation(Int(bank.code[address])) != nil else
      {
         fail(Failure.OPERATION, at: address)
         return nil
      }

      guard let command = try? bank.command(at: address) else
      {
         fail(Failure.OPERAND, at: address)
         return nil
      }

      commands[address] = command
      return command
   }

   // -- commands -----------------------------------------------------------------------------------------------------

   private mutating func note(_ command: AnimationBank.Command, _ text: String = "")
   {
      events.append(Event(frame: player.frame, lane: AnimationStepper.lane(command), address: command.address,
                          name: command.name, operands: bank.operand_words(command), note: text))
   }

   /// Stops at a command that can't be run.
   private mutating func refuse(_ command: AnimationBank.Command, _ error: String = Failure.OPERAND,
                                _ text: String? = nil)
   {
      fail(error, at: command.address)
      note(command, text ?? error)
   }

   /// Runs the command again in the next frame.
   private mutating func wait(_ command: AnimationBank.Command, _ text: String)
   {
      player.frames_to_wait = 1
      note(command, text)
   }

   private mutating func go(_ command: AnimationBank.Command, to address: Int, _ verb: String)
   {
      guard address < bank.code.count else
      {
         return refuse(command)
      }

      player.next = address
      note(command, "\(verb) to \(HexText.of(address))")
   }

   private mutating func run(_ command: AnimationBank.Command)
   {
      let values = command.operands.map(\.number)

      switch command.name
      {
         case _ where command.number >= AnimationOperation.FIRST_GAME:
            player.next = command.end
            note(command, "the game's command: its behaviour is the game's")

         case "end":
            guard player.visuals == 0, player.sound_tasks == 0 else
            {
               return wait(command, "waits for the visuals and sound tasks")
            }

            (player.next, player.is_active) = (command.end, false)
            note(command, "the script ends")

         case "wait_visual":
            guard player.visuals == 0 else
            {
               return wait(command, "waits (\(player.visuals) visual)")
            }

            (player.next, player.frames_to_wait) = (command.end, 0)
            note(command)

         case "wait_sound":
            guard player.sound_tasks == 0, player.frame >= sound_end else
            {
               return wait(command, "waits for the sound")
            }

            (player.next, player.frames_to_wait) = (command.end, 0)
            note(command)

         case "return":
            guard let address = player.calls.popLast() else
            {
               return refuse(command, Failure.CALLS, "return without a call")
            }

            player.next = address
            note(command, "returns")

         case "create_sprite", "create_task", "create_sound_task":
            player.next = command.end
            make(command)

         default:
            player.next = command.end
            run_on(command, values)
      }
   }

   /// Runs a command that goes on behind itself unless it jumps.
   private mutating func run_on(_ command: AnimationBank.Command, _ values: [Int])
   {
      switch command.name
      {
         case "delay":
            player.is_waiting = true
            player.frames_to_wait = values[0] == 0 ? AnimationStepper.SHORTEST_WAIT : values[0]
            note(command, "the next command runs \(values[0] + AnimationStepper.DELAY_EXTRA) frames later")

         case "load_gfx":
            (player.is_waiting, player.frames_to_wait) = (true, 1)
            note(command, "the next command runs \(1 + AnimationStepper.DELAY_EXTRA) frames later")

         case "jump":
            go(command, to: values[0], "jumps")

         case "call":
            guard player.calls.count < AnimationStepper.MAX_CALLS else
            {
               return refuse(command, Failure.CALLS)
            }

            player.calls.append(player.next)
            go(command, to: values[0], "calls")

         case "set_arg":
            guard player.arguments.indices.contains(values[0]) else
            {
               return refuse(command)
            }

            player.arguments[values[0]] = values[1]
            note(command)

         case "jump_if_arg_eq":
            guard player.arguments.indices.contains(values[0]) else
            {
               return refuse(command)
            }

            player.arguments[values[0]] == values[1] ? go(command, to: values[2], "jumps") : note(command, "goes on")

         case "play_se":
            sound_end = settings.sound_frames > 0 ? player.frame + settings.sound_frames : sound_end
            note(command)

         case "set_blend" where values[0] >= AnimationStepper.BLEND_MODES,
              "bg_show" where values[0] >= AnimationStepper.LAYERS,
              "bg_scroll" where values[0] >= AnimationStepper.LAYERS:
            refuse(command)

         default:
            note(command)
      }
   }

   /// Makes a sprite or a task.
   private mutating func make(_ command: AnimationBank.Command)
   {
      let place = command.operands[0].number
      let kind = command.signature.first.flatMap(AnimationOperation.KIND_LETTERS.firstIndex)

      guard bank.symbols.indices.contains(place), bank.symbols[place].kind == kind else
      {
         return refuse(command)
      }

      // Arguments that aren't given keep their values.
      for (i, value) in (command.operands.last?.list ?? []).enumerated()
      {
         player.arguments[i] = value
      }

      let name = bank.symbols[place].name
      let lane = AnimationStepper.lane(command)
      let frames = (settings.lifetimes[name] ?? settings.default_lifetime).frames(player.arguments)
      visuals.append(Visual(lane: lane, name: name, made: player.frame, finished: player.frame + frames,
                            address: command.address))

      if lane == .sound
      {
         player.sound_tasks += 1
      }
      else
      {
         player.visuals += 1
      }

      note(command, "lives \(frames) frames")
   }
}
