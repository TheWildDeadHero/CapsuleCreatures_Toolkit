/// @file
/// See effect_error.h.
#include "compilers/effects/effect_error.h"

#include "text.h"

namespace jasper::effects
{

namespace
{

std::string placed(const std::string& file, Position position)
{
   std::string place = file.empty() ? "manifest" : file;
   return position.line != 0 ? message(place, ":", position.line, ":", position.column) : place;
}

} // namespace

EffectError::EffectError(const std::string& text, const std::string& file, Position position) :
   ManifestError(message(placed(file, position), ": ", text)),
   text_(text),
   file_(file),
   position_(position)
{
}

const std::string& EffectError::text() const
{
   return text_;
}

const std::string& EffectError::file() const
{
   return file_;
}

Position EffectError::position() const
{
   return position_;
}

std::string Diagnostic::severity() const
{
   return is_error ? "error" : "warning";
}

std::string Diagnostic::text() const
{
   return jasper::message(placed(file, position), ": ", severity(), ": ", message);
}

} // namespace jasper::effects
