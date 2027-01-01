namespace Jade.Core.Compilers.Scripts;

/// <summary>What the script language fixes itself; the rest comes from the <see cref="ScriptVmTable"/>.</summary>
internal static class ScriptLanguage
{
   /// <summary>The schema of a scripts manifest.</summary>
   public const string SCHEMA = "capsule.scripts/1";

   /// <summary>Stack depth when the manifest gives none.</summary>
   public const int DEFAULT_STACK_DEPTH = 20;

   /// <summary>Most an object_base may be.</summary>
   public const int MAX_OBJECT_BASE = 1;

   /// <summary>Most darkness levels of a world.</summary>
   public const int MAX_DARKNESS = 15;

   /// <summary>Highest value a variable holds.</summary>
   public const int MAX_VAR_VALUE = int.MaxValue;

   /// <summary>The words that cannot name anything, besides the lifetimes and types.</summary>
   public static readonly IReadOnlyList<string> WORDS =
   [
      "flag", "var", "const", "native", "script", "map_scripts", "when", "game", "not", "goto", "call", "of", "return",
      "end", "if", "else", "while", "switch", "case", "default", "set", "clear", "random", "msg", "msgbox",
      "wait_button", "close_msg", "yesno", "choice", "cancel", "delay", "yes", "no", "true", "false", "waits", "value",
      "move", "face", "hide", "show", "self", "player", "route", "wait_moves", "input_number", "wait_key", "msg_pos",
      "warp", "place", "scroll", "tint", "flash", "shake", "timer", "encounters", "pos_x", "pos_y", "facing",
      "map_index", "steps", "vehicle", "role_get", "role_set",
   ];

   /// <summary>The types of variables: their bytes and highest value.</summary>
   public static readonly IReadOnlyDictionary<string, (int width, long highest)> TYPES =
      new OrderedDictionary<string, (int, long)>
      {
         ["u8"] = (1, byte.MaxValue), ["u16"] = (2, ushort.MaxValue), ["u32"] = (4, int.MaxValue),
      };

   /// <summary>Statement words that are no keywords: a script may still name things so.</summary>
   public static readonly IReadOnlyList<string> PORT_WORDS =
   [
      "lock", "release", "wait_msg", "remove", "visible", "set_template", "door", "weather", "fade", "set_metatile",
      "respawn", "set_warp", "sound", "wait_sound", "mart", "wait_state", "override", "prop", "order", "menu", "name",
      "counter", "stat", "set_metatiles", "flicker_metatile",
   ];

   /// <summary>The directions, by their numbers.</summary>
   public static readonly IReadOnlyList<string> DIRECTIONS = ["down", "up", "left", "right"];

   /// <summary>Trigger kinds whose entries have a condition.</summary>
   public static readonly IReadOnlyList<string> CONDITION_KINDS = ["on_frame", "on_warp_into"];

   /// <summary>The kinds of `msgbox`.</summary>
   public static readonly IReadOnlyList<string> MSGBOX_KINDS = ["npc", "sign", "yesno", "autoclose"];

   /// <summary>Text box positions, by their numbers.</summary>
   public static readonly IReadOnlyList<string> MSG_POSITIONS = ["bottom", "middle", "top"];

   /// <summary>The kinds of `override`, by their numbers.</summary>
   public static readonly IReadOnlyList<string> OVERRIDE_KINDS = ["clear", "apply"];

   /// <summary>The names of the levels of a worlds tree.</summary>
   public static readonly IReadOnlyList<string> LEVEL_WORDS = ["world", "region", "subregion"];

   /// <summary>The manifest's "vm" switches: each one's values and their bits, the engine's own way first.</summary>
   public static readonly IReadOnlyDictionary<string, IReadOnlyDictionary<string, int>> VM_OPTIONS =
      new OrderedDictionary<string, IReadOnlyDictionary<string, int>>
      {
         ["resume"] = new OrderedDictionary<string, int> { ["same_frame"] = 0, ["next_frame"] = 1 },
         ["random"] = new OrderedDictionary<string, int> { ["scaled"] = 0, ["modulo"] = 2 },
         ["vars"] = new OrderedDictionary<string, int> { ["saturate"] = 0, ["wrap"] = 4 },
      };

   /// <summary>The bag statements.</summary>
   public static readonly IReadOnlyDictionary<string, ItemStatement> ITEM_STATEMENTS =
      new Dictionary<string, ItemStatement>
      {
         ["give_item"] = new("ItemGive", true, false), ["take_item"] = new("ItemTake", true, false),
         ["count_item"] = new("ItemCount", false, true), ["item_room"] = new("ItemQuery", true, true, "room"),
         ["item_pocket"] = new("ItemQuery", false, true, "pocket"), ["item_pc"] = new("ItemQuery", true, true, "pc"),
      };

   /// <summary>The box statements that move a record, and their opcodes.</summary>
   public static readonly IReadOnlyDictionary<string, string> BOX_STATEMENTS =
      new Dictionary<string, string> { ["deposit_box"] = "BoxDeposit", ["withdraw_box"] = "BoxWithdraw" };

   /// <summary>The box statements that only give a value, and their opcodes.</summary>
   public static readonly IReadOnlyDictionary<string, string> BOX_QUERIES =
      new Dictionary<string, string> { ["count_boxed"] = "BoxCount", ["open_boxes"] = "BoxesOpen" };

   /// <summary>The contact kinds about a call method; the others name a contact list.</summary>
   public static readonly IReadOnlyList<string> CONTACT_METHOD_KINDS =
      ["status", "odds", "fee", "call", "ringing", "answer", "ignore"];

   /// <summary>The operands after the name of a `contact` statement.</summary>
   public static readonly IReadOnlyDictionary<string, int> CONTACT_OPERANDS = new Dictionary<string, int>
   {
      ["add"] = 1, ["meet"] = 2, ["drop"] = 1, ["species"] = 1, ["calls"] = 1, ["role"] = 1, ["status"] = 1,
      ["odds"] = 1, ["fee"] = 1, ["call"] = 1,
   };

   /// <summary>The bits of `msg`'s words.</summary>
   public static readonly IReadOnlyDictionary<string, string> MSG_FLAGS = new Dictionary<string, string>
   {
      ["nowait"] = "kMessageNoWait", ["instant"] = "kMessageInstant", ["autoscroll"] = "kMessageAutoScroll",
   };

   /// <summary>The texts of an encounter's side, and their bits.</summary>
   public static readonly IReadOnlyDictionary<string, string> ENCOUNTER_TEXTS = new OrderedDictionary<string, string>
   {
      ["intro"] = "kEncounterHasIntro", ["defeat"] = "kEncounterHasDefeat", ["cannot"] = "kEncounterHasCannot",
   };

   /// <summary>The mode words of `encounter set`, and their bits.</summary>
   public static readonly IReadOnlyDictionary<string, string> ENCOUNTER_BITS = new OrderedDictionary<string, string>
   {
      ["pair"] = "kEncounterPair", ["rematch"] = "kEncounterRematch", ["no_music"] = "kEncounterNoMusic",
   };

   /// <summary>The sides of `encounter set`; `encounter select` knows all but the last.</summary>
   public static readonly IReadOnlyDictionary<string, string> ENCOUNTER_SIDES = new OrderedDictionary<string, string>
   {
      ["a"] = "kEncounterSideA", ["b"] = "kEncounterSideB", ["c"] = "kEncounterSideC",
      ["current"] = "kEncounterSideCurrent",
   };

   /// <summary>The words `face` takes besides the directions.</summary>
   public static readonly IReadOnlyDictionary<string, string> FACE_WORDS = new OrderedDictionary<string, string>
   {
      ["player"] = "kFacePlayer", ["self"] = "kFaceSelf", ["opposite_player"] = "kFaceOppositePlayer",
      ["encounter"] = "kFaceEncounter",
   };

   /// <summary>The words that name an object besides `self` and `player`.</summary>
   public static readonly IReadOnlyDictionary<string, string> OBJECT_WORDS = new OrderedDictionary<string, string>
   {
      ["camera"] = "kObjectCamera", ["last"] = "kObjectLast", ["selected"] = "kObjectSelected",
      ["encounter"] = "kObjectEncounter",
   };
}

/// <summary>A bag statement.</summary>
/// <param name="op">Its opcode.</param>
/// <param name="is_counted">Whether it takes a count.</param>
/// <param name="needs_result">Whether it needs a variable for its result.</param>
/// <param name="query">The kind of query it is, or null.</param>
internal sealed record ItemStatement(string op, bool is_counted, bool needs_result, string? query = null);
