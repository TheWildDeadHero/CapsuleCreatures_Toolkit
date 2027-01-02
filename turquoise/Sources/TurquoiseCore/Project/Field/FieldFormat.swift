/// The words of field profiles (capsule.field/1): the order of a frame on the maps, how the screen fades, what a warp
/// does and what happens after a step. They follow the engine's tools/field_compiler.py.
enum FieldFormat
{
   static let SCHEMA = "capsule.field/1"
   static let KEYS: Set<String> = ["schema", "frame", "parts", "fade", "warp", "step_events", "scripts", "intent",
                                   "field_cells", "editor"]
   static let FRAME = "frame"
   static let PARTS = "parts"

   // The frame.
   static let END = "end"
   static let HOOK = "hook:"
   static let HOOK_CONDITION = "hook_if:"
   static let PART = "part:"
   static let NOT = "!"
   static let FIRST = "first"
   static let WHEN = "when"
   static let DO = "do"
   static let ELSE = "else"
   static let STAGES: Set<String> = [
      "script_frame", "timer", "transition", "text_layer", "script", "field_held", "release", "field", "take_event",
      "field_effects", "parallel", "screen", "darkness", "banner", "timer_draw", "fade", "sprites", "map"]
   static let CONDITIONS: Set<String> = ["transitioning", "previewing", "script_running", "field_locked"]

   /// The stage that needs a condition above it, and that condition.
   static let RELEASE = "release"
   static let RELEASE_NEEDS = "script_running"

   // The fade.
   static let FADE = "fade"
   static let STYLE = "style"
   static let LINEAR = "linear"
   static let STEPPED = "stepped"
   static let DELTA = "delta"
   static let FADE_KEYS: [String: Set<String>] = [
      LINEAR: [STYLE, "frames"], STEPPED: [STYLE, DELTA, "alternate", "hold", "from_shown", "first_at_once"]]
   static let FADE_FLAGS = ["alternate", "from_shown", "first_at_once"]

   /// Levels of a fade, and the most of what is kept in a byte.
   static let FADE_FULL = 16
   static let BYTE_MAX = 255

   // The warp.
   static let WARP = "warp"
   static let WARP_KEYS: Set<String> = [
      "door_enter", "leave", "covered_until", "load_frames", "on_load_frame", "arrive_with", "arrive", "fade_in",
      "exit_door", "exit_hook", "field_runs", "starting"]

   /// Choices of a warp: the key, what happens without it, and the other.
   static let WARP_CHOICES = [("door_enter", "toward", "walk_up"), ("exit_door", "door_data", "walk_down")]

   /// Its lists of hooks, and whether they are conditions.
   static let WARP_LISTS = [("leave", false), ("covered_until", true), ("arrive", false)]
   static let LOAD_FRAMES = "load_frames"
   static let ON_LOAD_FRAME = "on_load_frame"
   static let ARRIVE_WITH = "arrive_with"
   static let ARRIVE_ENGINE = "engine"
   static let EXIT_HOOK = "exit_hook"
   static let FADE_IN = "fade_in"
   static let FADE_IN_STEP = "step"
   static let FIELD_RUNS = "field_runs"
   static let STARTING = "starting"

   // What follows a step.
   static let STEPS = "step_events"
   static let ORDER = "order"
   static let NO_STEP = "no_step_on"
   static let EVENT = "event"
   static let STEP_ITEMS = ["spotter", "on_frame", "event", "expiry", "trigger", "frame_trigger"]
   static let STEP_HOOKS = [("on_step", Hook.step_script), ("check", .check), ("event", .event)]
   static let STEP_DEFAULT = ["event", "expiry", "trigger"]
   static let BEHAVIORS = ["slide", "ledge", "push", "counter"]

   // Scripts and input.
   static let SCRIPTS = "scripts"
   static let SCRIPT_KEYS = ["end", "release", "spotters_stop", "start", "stop"]
   static let SPOTTERS_STOP = "spotters_stop"
   static let INTENT = "intent"

   // A script's map edits, where the game's ids are translated.
   static let CELLS = "field_cells"
   static let CELL_HOOKS = [("metatile", Hook.metatile), ("movement", .movement)]

   /// Functions of the game with arguments of their own.
   enum Hook
   {
      case step_script, check, event, script_start, script_end, intent, warp_start, metatile, movement

      /// What a profile writes before its name.
      var prefix: String
      {
         switch self
         {
            case .step_script:
               return "hook_script:"

            case .check, .script_end:
               return FieldFormat.HOOK

            case .event:
               return "hook_event:"

            case .script_start:
               return "hook_start:"

            case .intent:
               return "hook_intent:"

            case .warp_start:
               return "hook_warp:"

            case .metatile:
               return "hook_metatile:"

            case .movement:
               return "hook_movement:"
         }
      }
   }

   private static let NAME = Pattern(#"^[a-z_][a-z0-9_]*$"#)

   /// Whether a text can name a hook or a part.
   static func is_name(_ text: String) -> Bool { NAME.whole(text) != nil }

   /// A hook's name without what stands before it.
   static func bare(_ hook: Json) -> String?
   {
      return hook.text.map { text in text.firstIndex(of: ":").map { String(text[text.index(after: $0)...]) } ?? text }
   }
}
