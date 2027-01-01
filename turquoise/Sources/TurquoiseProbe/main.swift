import Foundation
import TurquoiseCore

// Answers calls to single functions of the core, for tests/parity/compare_compilers.py: one JSON request a line in,
// one JSON answer a line out. It is no part of the application.

while let line = readLine()
{
   var answer: Json

   do
   {
      answer = [ "ok": try Calls.answer(try JsonText.parse(line).object ?? JsonObject()) ]
   }
   catch
   {
      answer = [ "error": .string(words(for: error)) ]
   }

   print(JsonText.format_flat(answer))

   // The caller may wait for this answer before it asks again.
   fflush(stdout)
}
