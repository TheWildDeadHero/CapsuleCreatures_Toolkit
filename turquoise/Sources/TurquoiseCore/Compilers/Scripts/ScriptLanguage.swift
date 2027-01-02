/// The words of the script language, for one engine.
public struct ScriptLanguage
{
   /// The table the words come from.
   let machine: ScriptMachine

   let compares: [String]
   let lifetimes: [String]
   let triggers: [String]
   let transitions: [String]
   let queries: [String: Json]
   let warp_slots: [String]
   let encounter_kinds: [String]
   let encounter_fields: [String]
   let encounter_sides: [(word: String, value: Int)]
   let encounter_texts: [(word: String, bit: Int)]
   let encounter_bits: [(word: String, bit: Int)]
   let party_kinds: [String]
   let boxes_kinds: [String]
   let dex_kinds: [String]
   let plot_kinds: [String]
   let plot_answers: Set<String>
   let member_fields: [String]
   let message_flags: [String: Int]
   let object_words: [String: Int]
   let sounds: [(word: String, operands: Int)]

   /// Words that can't name anything.
   public let keywords: Set<String>

   static let WORDS: Set =
      ["flag", "var", "const", "native", "script", "map_scripts", "when", "game", "not", "goto", "call", "of", "return",
       "end", "if", "else", "while", "switch", "case", "default", "set", "clear", "random", "msg", "msgbox",
       "wait_button", "close_msg", "yesno", "choice", "cancel", "delay", "yes", "no", "true", "false", "waits", "value",
       "move", "face", "hide", "show", "self", "player", "route", "wait_moves", "input_number", "wait_key", "msg_pos",
       "warp", "place", "scroll", "tint", "flash", "shake", "timer", "encounters", "pos_x", "pos_y", "facing",
       "map_index", "steps", "vehicle", "role_get", "role_set"]

   /// Variable types, with their size in bytes and their highest value.
   static let TYPES: [String: (bytes: Int, highest: Int)] =
      ["u8": (1, Int(UInt8.max)), "u16": (2, Int(UInt16.max)), "u32": (4, Int(Int32.max))]

   /// Triggers with a condition.
   static let CONDITION_TRIGGERS: Set = ["on_frame", "on_warp_into"]
   static let DIRECTIONS = ["down", "up", "left", "right"]
   static let FACES = ["player", "self", "opposite_player", "encounter"]
   static let MESSAGE_BOXES = ["npc", "sign", "yesno", "autoclose"]
   static let MESSAGE_POSITIONS = ["bottom", "middle", "top"]
   static let ASSIGNMENTS: Set = ["=", "+=", "-=", "*=", "/=", "%=", "|=", "&="]
   static let LEVELS: Set = ["world", "region", "subregion"]
   static let SELF_SWITCHES: Set = ["A", "B", "C", "D"]

   /// The first words of the statements `ScriptParser+Fields` reads.
   static let FIELD_STATEMENTS =
      ["lock", "release", "wait_msg", "remove", "visible", "set_template", "door", "weather", "fade", "set_metatile",
       "respawn", "set_warp", "sound", "wait_sound", "mart", "wait_state", "override", "prop", "order", "menu", "name",
       "counter", "stat", "set_metatiles", "flicker_metatile"]

   /// The warp transition when a statement names none.
   static let DEFAULT_TRANSITION = "default"

   /// Reads an engine's words.
   public init(_ machine: ScriptMachine)
   {
      self.machine = machine
      compares = machine.words("Compare")
      lifetimes = machine.words("Lifetime")
      triggers = machine.words("TriggerKind")
      transitions = machine.words("Transition")
      queries = machine.values("Query", "object")
      warp_slots = machine.words("WarpSlot")
      encounter_kinds = machine.words("EncounterOp")
      encounter_fields = machine.words("EncounterField")
      encounter_sides = [("a", machine.constant("kEncounterSideA")), ("b", machine.constant("kEncounterSideB")),
                         ("c", machine.constant("kEncounterSideC")),
                         ("current", machine.constant("kEncounterSideCurrent"))]
      encounter_texts = [("intro", machine.constant("kEncounterHasIntro")),
                         ("defeat", machine.constant("kEncounterHasDefeat")),
                         ("cannot", machine.constant("kEncounterHasCannot"))]
      encounter_bits = [("pair", machine.constant("kEncounterPair")),
                        ("rematch", machine.constant("kEncounterRematch")),
                        ("no_music", machine.constant("kEncounterNoMusic"))]
      party_kinds = machine.words("PartyOp")
      boxes_kinds = machine.words("BoxesOp")
      dex_kinds = machine.words("DexOp")
      plot_kinds = machine.words("PlotOp")

      // Every kind from "pick" on answers, but "visit".
      plot_answers = Set(plot_kinds.drop { $0 != "pick" }).subtracting(["visit"])
      member_fields = machine.words("MemberField")
      message_flags = ["nowait": machine.constant("kMessageNoWait"), "instant": machine.constant("kMessageInstant"),
                       "autoscroll": machine.constant("kMessageAutoScroll")]
      object_words = ["camera": machine.constant("kObjectCamera"), "last": machine.constant("kObjectLast"),
                      "selected": machine.constant("kObjectSelected"),
                      "encounter": machine.constant("kObjectEncounter")]
      let operands = machine.values("SoundOp", "operands")
      sounds = machine.words("SoundOp").map { ($0, operands[$0]?.integer ?? 0) }
      keywords = ScriptLanguage.WORDS.union(lifetimes).union(ScriptLanguage.TYPES.keys)
   }
}
