/// Which buttons a preview presses while a text types.
enum KeyPolicy: String, CaseIterable
{
   /// No button: the text stops where it waits first.
   case none

   /// A press some time after each wait began.
   case advance

   /// A button held all along, which speeds the typing up, and let go before a press at each wait.
   case hold

   /// What the preview's list calls it.
   var label: String
   {
      switch self
      {
         case .none: return "No button"
         case .advance: return "Press at each wait"
         case .hold: return "Hold the button"
      }
   }
}

/// A text typed to its end in a window, with the pixels of every display frame.
struct TextRun
{
   /// Most display frames a text is typed for: a minute.
   static let MAX_FRAMES = 3600

   /// Display frames from the start of a wait to the press that ends it.
   private static let PRESS_AFTER = 30

   /// The window's size in pixels.
   let w: Int
   let h: Int

   /// The palette entries after each display frame; the first are those before anything typed.
   private(set) var frames: [[UInt8]] = []

   /// The display frames in which a wait for a button began.
   private(set) var waits: [Int] = []

   /// The display frame in which the text was done, or nil.
   private(set) var done: Int?

   /// Display frames that changed the window.
   private(set) var typed = 0

   init(_ codes: [Int], _ settings: TextWindowSettings, _ font: CompiledFont, _ keys: KeyPolicy,
        fonts: [Int: CompiledFont] = [:], placeholders: [Int: [Int]] = [:], _ rules: TextWindowRules)
   {
      let window = TextWindow(settings, font, fonts: fonts, placeholders: placeholders, rules)
      (w, h) = (window.width, window.height)

      if window.is_open
      {
         window.print(codes)
      }

      frames = [window.pixels]
      var (frame, waited) = (0, 0)
      var is_sped_up = false

      while window.is_busy, frame < TextRun.MAX_FRAMES
      {
         let was_waiting = window.is_waiting
         waited = was_waiting ? waited + 1 : 0
         let (pressed, held) = TextRun.buttons(keys, window, waited, &is_sped_up)
         window.update(pressed: pressed, held: held)
         frame += 1

         if window.is_waiting, !was_waiting
         {
            waits.append(frame)
         }

         typed += window.pixels == frames[frame - 1] ? 0 : 1
         frames.append(window.pixels)

         if keys == .none, window.is_waiting
         {
            break
         }
      }

      done = window.is_busy ? nil : frame
   }

   private static func buttons(_ keys: KeyPolicy, _ window: TextWindow, _ waited: Int,
                               _ is_sped_up: inout Bool) -> (pressed: Bool, held: Bool)
   {
      let presses = window.is_waiting && waited >= PRESS_AFTER

      switch keys
      {
         case .none:
            return (false, false)

         case .advance:
            return (presses, presses)

         case .hold where window.is_waiting:
            return (presses, waited < PRESS_AFTER - 1 || presses)

         case .hold:
            let starts = !is_sped_up && window.reading != nil && window.pause == .none && window.lead == 0 &&
                         (window.timer != 0 || window.settings.typing == .interval)
            is_sped_up = is_sped_up || starts
            return (starts, true)
      }
   }

   /// The display frames worth looking at: where each wait begins, and where the text is done.
   var stops: [Int]
   {
      let last = done ?? frames.count - 1
      return waits.last == last ? waits : waits + [last]
   }

   /// A line about how long it took.
   var summary: String
   {
      let end = done.map { "Done at frame \($0)" } ?? "Not done after \(frames.count - 1) frames"
      let begins = waits.isEmpty ? "none" : waits.map(String.init).joined(separator: ", ")
      return "\(end); waits begin at \(begins); \(typed) frames drew"
   }
}
