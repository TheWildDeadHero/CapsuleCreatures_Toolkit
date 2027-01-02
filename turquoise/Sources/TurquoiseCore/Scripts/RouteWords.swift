/// The steps of move routes as the script editor offers and explains them.
enum RouteWords
{
   /// A step word: what may follow it, how it is written and what it does.
   struct Step
   {
      let word: String
      let arguments: [String]
      let help: String
   }

   private static let DIRECTIONS = ["up", "down", "left", "right"]
   private static let SWITCH = ["on", "off"]

   static let STEPS: [Step] =
      DIRECTIONS.map { Step(word: $0, arguments: [], help: "\($0) [n]: walks n cells (1-255, 1 when left out)") } +
      [Step(word: "random", arguments: [], help: "one step in a random direction"),
       Step(word: "toward", arguments: [], help: "one step towards the player"),
       Step(word: "away", arguments: [], help: "one step away from the player"),
       Step(word: "forward", arguments: [], help: "one step the way it faces"),
       Step(word: "backward", arguments: [], help: "one step backwards; it keeps facing the same way"),
       Step(word: "jump", arguments: [], help: "jump dx dy: jumps to a cell up to 8 away (jump 0 0: in place)"),
       Step(word: "wait", arguments: [], help: "wait n: waits n frames (1-65535)"),
       Step(word: "face", arguments: DIRECTIONS + ["toward", "away", "original"],
            help: "face DIRECTION: turns; towards or away from the player, or back to the facing of its page"),
       Step(word: "turn", arguments: ["right", "left", "around", "random"],
            help: "turns 90 degrees right or left, 180 degrees, or at random"),
       Step(word: "set", arguments: [], help: "set FLAG: sets a flag of the scripts"),
       Step(word: "clear", arguments: [], help: "clear FLAG: clears a flag of the scripts"),
       Step(word: "speed", arguments: [], help: "speed n: 1-4, 2 is walking; the player's too for the rest of the " +
                                                "route"),
       Step(word: "frequency", arguments: [], help: "frequency n: 1-5, how often it moves by itself; 5 is at once"),
       option("walk_anim", "its legs move while it walks"), option("step_anim", "its legs move while it stands"),
       option("direction_fix", "it keeps facing the same way"), option("through", "it walks through everything"),
       option("on_top", "it is drawn over everything"),
       Step(word: "sprite", arguments: [], help: "sprite sprite:NAME: changes the sprite"),
       Step(word: "show", arguments: [], help: "shows the sprite"),
       Step(word: "hide", arguments: [], help: "hides the sprite; it still blocks"),
       Step(word: "in_place", arguments: DIRECTIONS,
            help: "in_place DIRECTION [speed]: walks in place for the time of one step, facing there"),
       Step(word: "step", arguments: [], help: "step NAME [n]: a step of the game's own; waits until it is done")]

   static let WORDS = STEPS.map(\.word)

   static func step(_ word: String) -> Step? { STEPS.first { $0.word == word } }

   private static func option(_ word: String, _ effect: String) -> Step
   {
      return Step(word: word, arguments: SWITCH, help: "\(word) on | off: \(effect)")
   }
}
