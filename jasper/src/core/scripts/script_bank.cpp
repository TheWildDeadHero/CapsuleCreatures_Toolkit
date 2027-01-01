/// @file
/// See script_bank.h.
#include "scripts/script_bank.h"

#include "text.h"

namespace jasper
{

std::string ScriptDiagnostic::words() const
{
   return message(place.words(), ": ", is_error ? "error" : "warning", ": ", reason);
}

} // namespace jasper
