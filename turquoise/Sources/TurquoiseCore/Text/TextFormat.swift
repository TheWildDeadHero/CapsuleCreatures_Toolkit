/// The engine's text codes (capsule::text) and the markup that stands for them.
public enum TextFormat
{
   /// Highest glyph code.
   public static let MAX_GLYPH_CODE = 0xF9

   /// Wait for a button, then continue.
   public static let PROMPT = 0xFA

   /// Wait for a button, then clear the box.
   public static let PAGE_BREAK = 0xFB

   /// Control escape: the next byte names the control.
   public static let CONTROL = 0xFC

   /// Placeholder escape: the next byte names the argument.
   public static let PLACEHOLDER = 0xFD

   /// Continue on the next row.
   public static let NEWLINE = 0xFE

   /// End of the text.
   public static let END = 0xFF

   /// The code every page gives the space.
   public static let SPACE = 0x20

   /// The code every page gives the digit 0; the others follow it.
   public static let DIGIT_ZERO = 0x30

   /// Battle placeholders, by name.
   public static let PLACEHOLDERS: [String: Int] =
      ["user": 0, "target": 1, "move": 2, "value": 3, "stat": 4, "party": 5, "passive": 6, "item": 7, "status": 8]

   /// First argument of a game's own field placeholders.
   public static let FIRST_FIELD_ARGUMENT = 0x80

   private static let LAST_FIELD_ARGUMENT = 0xFE

   /// Most field placeholders a game declares (an argument of 0xFF would read as the end).
   public static let MAX_FIELD_PLACEHOLDERS = LAST_FIELD_ARGUMENT - FIRST_FIELD_ARGUMENT + 1

   /// Simple controls, by markup name.
   static let CONTROLS = ["prompt": PROMPT, "page": PAGE_BREAK]

   /// A control after the escape: its byte and the width of each argument, in bytes.
   struct ControlCode
   {
      let code: Int
      let widths: [Int]

      init(_ code: Int, _ widths: Int...)
      {
         self.code = code
         self.widths = widths
      }
   }

   /// The controls behind the escape, by markup name.
   static let CONTROL_CODES: [String: ControlCode] =
   [
      "color": ControlCode(0x01, 1), "highlight": ControlCode(0x02, 1), "shadow": ControlCode(0x03, 1),
      "colors": ControlCode(0x04, 1, 1, 1), "palette": ControlCode(0x05, 1), "font": ControlCode(0x06, 1),
      "reset_font": ControlCode(0x07), "pause": ControlCode(0x08, 1), "wait_button": ControlCode(0x09),
      "wait_se": ControlCode(0x0A), "bgm": ControlCode(0x0B, 2), "escape": ControlCode(0x0C, 1),
      "shift_right": ControlCode(0x0D, 1), "shift_down": ControlCode(0x0E, 1), "fill": ControlCode(0x0F),
      "se": ControlCode(0x10, 2), "clear": ControlCode(0x11, 1), "skip_to": ControlCode(0x12, 1),
      "clear_to": ControlCode(0x13, 1), "min_spacing": ControlCode(0x14, 1), "lang_jp": ControlCode(0x15),
      "lang_en": ControlCode(0x16), "pause_music": ControlCode(0x17), "resume_music": ControlCode(0x18),
      "scroll": ControlCode(0x19), "icon": ControlCode(0x1A, 1), "name_end": ControlCode(0x1B),
      "dynamic": ControlCode(0x1C, 1),
   ]

   /// Most glyphs of a font that texts on background 3 can use.
   static let SMALL_FONT_GLYPHS = 96

   private static let BYTE_BITS = 8
   private static let BYTE_MASK = 0xFF

   /// A control's codes: the escape, its byte and its arguments, each little-endian in its width.
   static func control_codes(_ name: String, _ control: ControlCode, _ written: String,
                             _ where_: String) throws -> [Int]
   {
      let values = written.isEmpty ? [] : written.split(separator: ",", omittingEmptySubsequences: false)
                                                 .map { $0.trimmingCharacters(in: .whitespaces) }

      guard values.count == control.widths.count else
      {
         throw ManifestError("\(where_): {\(name)} takes \(control.widths.count) argument(s)")
      }

      var codes = [CONTROL, control.code]

      for (value, width) in zip(values, control.widths)
      {
         guard let number = PythonNumber.parse(value) else
         {
            throw ManifestError("\(where_): {\(name)}: \(JsonText.repr(value)) is not a number")
         }

         guard number >= 0, number < 1 << (BYTE_BITS * width) else
         {
            throw ManifestError("\(where_): {\(name)}: \(number) does not fit \(width) byte(s)")
         }

         for byte in 0..<width
         {
            let part = number >> (BYTE_BITS * byte) & BYTE_MASK

            guard part != END else
            {
               throw ManifestError("\(where_): {\(name)}: an argument byte of 0xFF would read as the end of the text")
            }

            codes.append(part)
         }
      }

      return codes
   }

   /// The argument bytes of a game's field placeholders, by name.
   public static func field_placeholders(_ names: [String], _ where_: String = "placeholders") throws -> [String: Int]
   {
      let controls = CONTROLS.keys.sorted() + CONTROL_CODES.keys.sorted()
      var arguments: [String: Int] = [:]

      for name in names
      {
         guard is_name(name, allows_part: true) else
         {
            throw ManifestError("\(where_): placeholder name \(JsonText.repr(name)) must be a lower-case identifier")
         }

         guard !controls.contains(name) else
         {
            throw ManifestError("\(where_): {\(name)} is a control (\(controls.joined(separator: ", ")) are reserved)")
         }

         guard arguments[name] == nil else
         {
            throw ManifestError("\(where_): placeholder {\(name)} is declared twice")
         }

         guard arguments.count < MAX_FIELD_PLACEHOLDERS else
         {
            throw ManifestError("\(where_): at most \(MAX_FIELD_PLACEHOLDERS) field placeholders")
         }

         arguments[name] = FIRST_FIELD_ARGUMENT + arguments.count
      }

      return arguments
   }

   /// Whether a text is a lower-case identifier, optionally with a part after a colon ("str:1").
   static func is_name(_ text: String, allows_part: Bool) -> Bool
   {
      let parts = text.split(separator: ":", omittingEmptySubsequences: false)
      let is_digit = { (c: Unicode.Scalar) in ("0"..."9").contains(c) }
      let is_letter = { (c: Unicode.Scalar) in ("a"..."z").contains(c) || c == "_" }
      let starts_well = parts[0].unicodeScalars.first.map(is_letter) == true
      return starts_well && parts.count <= (allows_part ? 2 : 1) &&
             parts.allSatisfy { part in
                !part.isEmpty && part.unicodeScalars.allSatisfy { is_letter($0) || is_digit($0) }
             }
   }
}
