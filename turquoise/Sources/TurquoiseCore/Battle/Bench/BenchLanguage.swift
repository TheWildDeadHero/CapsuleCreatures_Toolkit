/// The words of a bench scenario (a test battle in the game's bench folder): what its keys and values may be.
public enum BenchLanguage
{
   public static let SCHEMA = "capsule.bench/1"

   /// The engine's own random number generator.
   public static let DEFAULT_RNG = "default"

   /// The traces a scenario or a run turns on.
   public static let TRACES = ["rng", "vm", "events"]

   /// The switch for the owner texts in a scenario's transcript.
   static let OWNER_TEXTS_KEY = "owner_texts"

   /// Who decides for a party. A party that states nobody, and a new scenario's foe, has the first.
   public static let CONTROLLERS = ["ai", "human"]
   static let PLAYER_CONTROLLER = CONTROLLERS[1]

   /// What a party may be besides its members.
   public static let PARTY_FLAGS = ["no_escape", UNOWNED_FLAG]
   static let UNOWNED_FLAG = "unowned"

   /// The questions of effect code an answer is for.
   public static let ANSWER_KINDS = ["choice", "learn_move", "switch_target"]

   /// How a run stops: at the battle's end, or after a count of turns or steps.
   public static let STOP_KINDS = [STOP_END, "turns", "steps"]
   static let STOP_END = "end"

   static let SCENARIO_KEYS: Set = ["schema", "name", "description", "expect", "rng", "format", "seed", "no_escape",
                                    "field", "parties", "pokes", "choices", "answers", "stop", "step_limit", "trace",
                                    OWNER_TEXTS_KEY]
   static let FIELD_KEYS: Set = ["weather", "weather_turns"]
   static let PARTY_KEYS: Set = ["side", "controller", "data", "members", "flags", "rank", "ai", "bag"]
   static let ITEM_CHOICE_KEYS: Set = ["item", "target", "member", "slot"]
   static let MOVE_CHOICE_KEYS: Set = ["move", "target", "switch"]
   static let MEMBER_KEYS: Set = ["species", "level", "seed", "moves", "resources", "passive_slot", "trait", "item",
                                  "hp", "status", "status_counter", "experience"]
   static let POKE_KEYS: Set = ["party", "member", "hp", "status", "status_counter", "status_aux", "counters", "item",
                                "volatiles", "stages", "resources"]

   /// Keys the bench no longer takes: why, and what the others are called now.
   static let RETIRED_MEMBER_KEYS = [("pp", "PP is a resource now: \"resources\": {\"pp\": [n per move slot]}")]
   static let RETIRED_POKE_KEYS = [("status_turns", "status_counter"), ("escalation", "status_aux")]

   static let MAX_PARTIES = 6
   static let HIGHEST_SEED = 0xFFFF_FFFF
   static let MOST_STEPS = HIGHEST_SEED >> 1
   static let SLOT_KEY = "passive_slot"

   /// Whether a value can name a generator.
   static func is_generator_name(_ value: Json) -> Bool
   {
      return value.text.map(BattleChecks.is_lower_name) == true
   }
}
