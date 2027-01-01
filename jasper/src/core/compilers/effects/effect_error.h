/// @file
/// What is wrong with effect logic, and where.
#pragma once

#include <string>

#include "errors.h"

namespace jasper::effects
{

/// A place in a source file; line 0 for none.
struct Position
{
   int line = 0;
   int column = 0;

   bool operator==(const Position&) const = default;
};

/// Logic that can't be read.
class EffectError : public ManifestError
{
public:
   explicit EffectError(const std::string& text, const std::string& file = "", Position position = {});

   const std::string& text() const;
   const std::string& file() const;
   Position position() const;

private:
   std::string text_;
   std::string file_;
   Position position_;
};

/// An error or a warning of the compiler.
struct Diagnostic
{
   std::string code;      ///< Which rule it is about.
   bool is_error;
   std::string message;
   std::string file;      ///< Empty for logic kept in the manifest.
   Position position;

   /// The severity as the messages name it.
   std::string severity() const;

   /// The whole line: place, severity and message.
   std::string text() const;
};

} // namespace jasper::effects
