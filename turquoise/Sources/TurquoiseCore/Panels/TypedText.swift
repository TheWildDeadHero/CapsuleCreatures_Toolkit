/// A text being typed: it is handed on when the user pauses, so a sentence is one undo step and not fifty.
final class TypedText
{
   /// Seconds after the last key.
   private static let PAUSE = 0.4

   /// The text as it is in the field while it isn't handed on yet, or nil.
   private(set) var text: String?

   private var waiting: WaitingWork?
   private var hand_on: ((String) -> Void)?

   /// Takes the text after a key.
   func type(_ text: String, _ host: PanelHost, then hand_on: @escaping (String) -> Void)
   {
      waiting?.cancel()
      (self.text, self.hand_on) = (text, hand_on)
      waiting = host.later(TypedText.PAUSE) { [weak self] in self?.finish() }
   }

   /// Hands the text on now.
   func finish()
   {
      guard let text, let hand_on else
      {
         return
      }

      drop()
      hand_on(text)
   }

   /// Forgets what isn't handed on yet.
   func drop()
   {
      waiting?.cancel()
      (text, hand_on, waiting) = (nil, nil, nil)
   }
}
