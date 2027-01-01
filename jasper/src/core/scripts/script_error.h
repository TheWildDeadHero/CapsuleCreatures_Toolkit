/// @file
/// A script source or its manifest is wrong, at a place.
#pragma once

#include <string>

#include "errors.h"

namespace jasper
{

/// A place in a script source, or in its manifest.
struct ScriptPlace
{
   std::string file = {};   ///< The source (empty: the manifest).
   int line = 0;            ///< From 1; 0: none.
   int column = 0;          ///< From 1; 0: none.

   /// The place as messages show it.
   std::string words() const;

   bool operator==(const ScriptPlace&) const = default;
};

class ScriptError : public StudioError
{
public:
   explicit ScriptError(const std::string& reason, const ScriptPlace& place = {});

   /// What is wrong, without the place.
   const std::string& reason() const;
   const ScriptPlace& place() const;

private:
   std::string reason_;
   ScriptPlace place_;
};

} // namespace jasper
