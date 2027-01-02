/// The pad from one display frame to the next, with its one repeat counter.
struct KeyPad
{
   /// The keys of a display frame, as bits.
   struct Keys
   {
      /// Down now.
      let held: Int

      /// Gone down in this frame.
      let pressed: Int

      /// Gone down, or held long enough to count again.
      let repeated: Int
   }

   /// Display frames until held keys repeat (0: never), and from one repeat to the next.
   let first: Int
   let next: Int

   private var held = 0
   private var counter = 0

   init(first: Int, next: Int)
   {
      self.first = first
      self.next = next
   }

   /// Reads the keys held in the next frame.
   mutating func read(_ now: Int) -> Keys
   {
      let pressed = now & ~held
      var repeated = pressed

      if now != 0, now == held, first != 0
      {
         counter = max(0, counter - 1)

         if counter == 0
         {
            (repeated, counter) = (now, next)
         }
      }
      else
      {
         counter = first
      }

      held = now
      return Keys(held: now, pressed: pressed, repeated: repeated)
   }
}
