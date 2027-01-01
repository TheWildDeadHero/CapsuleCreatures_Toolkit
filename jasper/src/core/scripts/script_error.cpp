/// @file
/// See script_error.h.
#include "scripts/script_error.h"

#include "text.h"

namespace jasper
{

std::string ScriptPlace::words() const
{
   std::string name = file.empty() ? "manifest" : file;
   return line == 0 ? name : message(name, ":", line, ":", column);
}

ScriptError::ScriptError(const std::string& reason, const ScriptPlace& place)
   : StudioError(message(place.words(), ": ", reason)), reason_(reason), place_(place)
{
}

const std::string& ScriptError::reason() const
{
   return reason_;
}

const ScriptPlace& ScriptError::place() const
{
   return place_;
}

} // namespace jasper
