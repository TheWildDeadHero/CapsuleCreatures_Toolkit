/// The engine's sequence commands and the words sequence manifests use for them.
enum SequenceFormat
{
   static let SCHEMA = "capsule.sequence/1"

   /// The engine's commands, in its order.
   enum Operation: Int
   {
      case end, wait, wait_for, fade, video_mode, bg_load, bg_show, bg_pos, bg_scroll, blend, blend_ramp, spr_load,
           spr_show, spr_pos, spr_move, spr_anim, spr_obj_window, spr_affine, spr_blend, emitter, pal_anim,
           pal_fade_color, pal_fade, scanline, window, window_move, text_box, text_style, text, text_clear, map_show,
           map_camera, map_scroll, song, song_fade, sfx, jump, branch, repeats, for_each, next, goto
   }

   /// The keys each command of a manifest takes. Some stand for a command of another name.
   static let COMMAND_KEYS: [String: Set<String>] =
      ["end": [], "wait": ["frames"], "wait_for": ["what", "slot", "keys", "frame", "cond"],
       "fade": ["dir", "color", "frames"], "video_mode": ["mode"], "bg_load": ["bg", "asset"], "bg_show": ["bg"],
       "bg_hide": ["bg"], "bg_pos": ["bg", "x", "y"], "bg_scroll": ["bg", "vx", "vy"],
       "blend": ["mode", "src", "tgt", "src_layers", "tgt_layers"], "blend_ramp": ["src", "tgt", "frames"],
       "spr_load": ["slot", "asset"], "spr_show": ["slot"], "spr_hide": ["slot"], "spr_pos": ["slot", "x", "y"],
       "spr_move": ["slot", "vx", "vy", "frames"], "spr_anim": ["slot", "anim"], "spr_obj_window": ["slot", "on"],
       "spr_affine": ["slot", "scale", "angle", "frames"], "spr_blend": ["slot", "on"],
       "emitter": ["slot", "on", "asset"], "pal_anim": ["slot", "on", "asset"],
       "pal_fade": ["palettes", "color", "amount", "frames"], "scanline": ["bg", "on", "asset"],
       "window": ["win", "flags", "x0", "y0", "x1", "y1"], "window_move": ["win", "x0", "y0", "x1", "y1", "frames"],
       "text_box": ["open", "x", "y", "w", "h"], "text_style": ["style"],
       "text": ["target", "x", "y", "align", "typed", "asset"], "text_clear": ["target", "row", "rows"],
       "map_show": ["asset"], "map_hide": [], "map_camera": ["x", "y"], "map_scroll": ["vx", "vy"],
       "song": ["asset", "fade_in"], "song_stop": [], "song_fade": ["frames"], "sfx": ["asset"], "label": ["name"],
       "jump": ["to"], "if": ["cond", "not", "to"], "repeat": ["count"], "for_each": ["list", "max"], "next": [],
       "goto": ["to"]]

   static let TOP_KEYS: Set = ["schema", "id", "exits", "conditions", "lists", "macros", "start", "stages"]
   static let STAGE_KEYS: Set = ["name", "flags", "skip", "timeout", "on", "combos", "tracks", "fast_forward"]
   static let ON_KEYS: Set = ["done", "skip", "timeout", "song_end"]
   static let COMBO_KEYS: Set = ["held", "pressed", "to", "cond"]
   static let FAST_FORWARD_KEYS: Set = ["keys", "speed", "cond"]
   static let MACRO_KEYS: Set = ["params", "body"]

   /// The console's keys, in the order of their bits.
   static let KEYS = ["A", "B", "SELECT", "START", "RIGHT", "LEFT", "UP", "DOWN", "R", "L"]

   /// What blending draws on, with the engine's bits.
   static let LAYERS = ["bg0": 1, "bg1": 2, "bg2": 4, "bg3": 8, "obj": 16, "backdrop": 32]
   static let BLEND_MODES = ["off", "alpha", "brighten", "darken"]
   static let TEXT_TARGETS = ["bg0", "bg1", "bg2", "bg3", "box"]
   static let SMALL_TEXT_TARGET = "bg3"
   static let ALIGNMENTS = ["left", "center", "right"]
   static let WAITS = ["fade", "sprite", "text", "input", "song_end", "song_frame", "blend", "pal_fade", "window",
                       "cond"]
   static let STAGE_FLAGS = ["reset_visuals": 1, "seed_on_press": 2, "exit_on_song_end": 4]
   static let EXIT_ON_SONG_END = 4

   /// The asset that stands for a list's current item.
   static let ITEM = "$item"
   static let ITEM_KEY: UInt32 = 0xFFFFFFFF

   static let NO_TARGET = 0xFF
   static let EXIT_FLAG = 0x80

   static let MAX_STAGES = 128
   static let MAX_EXITS = 127
   static let MAX_CONDITIONS = 255
   static let MAX_LISTS = 255
   static let MAX_LOOP_DEPTH = 2
   static let MAX_COMBOS = 255
   static let MAX_COMMANDS = 0xFFFF
   static let MAX_MACRO_DEPTH = 8

   static let BYTE_BITS = 8
   static let WORD_BITS = 16
   static let BG_BITS = 2
   static let WEIGHT_BITS = 5
   static let MAX_WEIGHT = 16
   static let WORD_MASK = 0xFFFF
   static let SPEEDS = 2...16
   static let DEFAULT_SPEED = 2
   static let FADE_IN = 1
   static let FADE_WHITE = 2
   static let VIDEO_MODES = 0...2
   static let ALIGN_SHIFT = 3
   static let TYPED_SHIFT = 5

   /// Fixed point numbers have eight binary places.
   static let ONE = 256.0
   static let TURN_DEGREES = 360.0
   static let TURN_UNITS = 65536.0
   static let SPRITE_PALETTE_BIT = 16
   static let LAST_PALETTE = 15
}

/// Reads the numbers and names of sequence commands as the engine's tool does, which also takes numbers in texts.
enum SequenceValue
{
   private static let SIGNED = Int(Int16.min)...Int(Int16.max)

   /// A value as messages show it.
   static func shown(_ value: Json) -> String { value.text ?? JsonText.repr(value) }

   /// A whole number, cut off after the point.
   static func whole(_ value: Json, _ where_: String) throws -> Int
   {
      let found: Int?

      switch value
      {
         case .bool(let flag):
            found = flag ? 1 : 0

         case .double(let number):
            found = Int(exactly: number.rounded(.towardZero))

         case .string(let text):
            found = Int(text.filter { !$0.isWhitespace && $0 != "_" })

         default:
            found = value.integer
      }

      guard let found else
      {
         throw ManifestError("\(where_): \(shown(value)) is not a number")
      }

      return found
   }

   /// A number with a part after its point.
   static func number(_ value: Json, _ where_: String) throws -> Double
   {
      let found: Double?

      switch value
      {
         case .double(let number):
            found = number

         case .string(let text):
            found = Double(text.filter { !$0.isWhitespace && $0 != "_" })

         default:
            found = Double(try whole(value, where_))
      }

      guard let found, found.isFinite else
      {
         throw ManifestError("\(where_): \(shown(value)) is not a number")
      }

      return found
   }

   /// A number of so many bits.
   static func unsigned(_ value: Json, _ bits: Int, _ where_: String, _ name: String) throws -> Int
   {
      guard !value.is_null else
      {
         throw ManifestError("\(where_): missing \(name)")
      }

      let found = try whole(value, where_)
      let highest = 1 << bits - 1

      guard (0...highest).contains(found) else
      {
         throw ManifestError("\(where_): \(name) \(shown(value)) out of range 0..\(highest)")
      }

      return found
   }

   /// The 16 bits of a signed whole number.
   static func signed(_ value: Json, _ where_: String) throws -> Int
   {
      let found = try whole(value, where_)

      guard SIGNED.contains(found) else
      {
         throw ManifestError("\(where_): \(shown(value)) out of int16 range")
      }

      return found & SequenceFormat.WORD_MASK
   }

   /// The 16 bits of a signed fixed point number.
   static func fixed(_ value: Json, _ where_: String) throws -> Int
   {
      let found = (try number(value, where_) * SequenceFormat.ONE).rounded(.toNearestOrEven)

      guard found >= Double(SIGNED.lowerBound), found <= Double(SIGNED.upperBound) else
      {
         throw ManifestError("\(where_): \(shown(value)) out of Q8.8 range")
      }

      return Int(found) & SequenceFormat.WORD_MASK
   }

   /// An asset's key.
   static func asset(_ value: Json, _ where_: String) throws -> Int
   {
      guard value.text != SequenceFormat.ITEM else
      {
         return Int(SequenceFormat.ITEM_KEY)
      }

      guard let text = value.text, let mark = text.firstIndex(of: ":") else
      {
         throw ManifestError("\(where_): asset reference must be 'namespace:NAME', got \(JsonText.repr(value))")
      }

      return Int(try Manifests.asset_key(String(text[..<mark]), String(text[text.index(after: mark)...]), where_))
   }

   /// The items of a list that may be missing. A text counts as its characters, none of which is a name here.
   private static func items(_ value: Json, _ where_: String) throws -> [Json]
   {
      guard value.is_truthy else
      {
         return []
      }

      if let text = value.text
      {
         return text.unicodeScalars.map { .string(String($0)) }
      }

      guard let listed = value.array else
      {
         throw ManifestError("\(where_): expected a list, got \(JsonText.repr(value))")
      }

      return listed.items
   }

   /// A bit per key named.
   static func keys(_ value: Json, _ where_: String) throws -> Int
   {
      return try items(value, where_).reduce(0) { mask, name in
         guard let bit = name.text.flatMap({ SequenceFormat.KEYS.firstIndex(of: $0.uppercased()) }) else
         {
            throw ManifestError("\(where_): unknown key \(JsonText.repr(name)) (expected one of " +
                                "\(JsonText.repr(.strings(SequenceFormat.KEYS))))")
         }

         return mask | 1 << bit
      }
   }

   /// A bit per blend layer named.
   static func layers(_ value: Json, _ where_: String) throws -> Int
   {
      return try items(value, where_).reduce(0) { mask, name in
         guard let bit = name.text.flatMap({ SequenceFormat.LAYERS[$0] }) else
         {
            throw ManifestError("\(where_): unknown layer \(JsonText.repr(name))")
         }

         return mask | bit
      }
   }

   /// A bit per palette of specifications such as "bg:0-3", "obj:5" and "bg:all"; sprites' palettes come second.
   static func palettes(_ value: Json, _ where_: String) throws -> Int
   {
      var mask = 0

      for item in try items(value, where_)
      {
         let parts = shown(item).split(separator: ":", omittingEmptySubsequences: false).map(String.init)
         let ends = parts.count == 2 ? parts[1].split(separator: "-", omittingEmptySubsequences: false) : []
         let is_all = parts.count == 2 && parts[1] == "all"
         let numbers = is_all ? [0, SequenceFormat.LAST_PALETTE] : ends.compactMap {
            $0.utf8.allSatisfy((UInt8(ascii: "0")...UInt8(ascii: "9")).contains) ? Int($0) : nil
         }

         guard ["bg", "obj"].contains(parts[0]), let first = numbers.first, let last = numbers.last,
               is_all || numbers.count == ends.count, numbers.count <= 2 else
         {
            throw ManifestError("\(where_): palette spec \(JsonText.repr(item)) must look like 'bg:0-3', 'obj:5', " +
                                "'bg:all'")
         }

         guard first <= last, last <= SequenceFormat.LAST_PALETTE else
         {
            throw ManifestError("\(where_): palette range \(JsonText.repr(item)) outside 0-15")
         }

         let base = parts[0] == "bg" ? 0 : SequenceFormat.SPRITE_PALETTE_BIT
         mask = (first...last).reduce(mask) { $0 | 1 << (base + $1) }
      }

      guard mask != 0 else
      {
         throw ManifestError("\(where_): pal_fade needs at least one palette")
      }

      return mask
   }

   /// A "#rrggbb" color as the console's number.
   static func color(_ value: Json, _ where_: String) throws -> Int
   {
      guard let color = try? Color5(manifest: value, where_) else
      {
         throw ManifestError("\(where_): color must be '#rrggbb'")
      }

      return color.bgr555
   }

   /// A sorted list of names as messages show it.
   static func listed(_ names: some Sequence<String>) -> String { JsonText.repr(.strings(names.sorted())) }
}
