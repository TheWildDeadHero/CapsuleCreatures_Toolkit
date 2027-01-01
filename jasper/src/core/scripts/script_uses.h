/// @file
/// Finds and changes where script sources use a name.
#pragma once

#include <cstddef>
#include <string>
#include <vector>

#include "scripts/script_lexer.h"

namespace jasper::script_uses
{

/// Which tokens name a declared script, flag, variable, constant or native. Labels, build variants, map names and the
/// names of a native's parameters are none.
/// @return their places in the list
std::vector<size_t> places_of(const std::string& name, const std::vector<ScriptToken>& tokens);

/// Where a token starts in a source, in bytes.
class Places
{
public:
   explicit Places(const std::string& source);

   size_t of(const ScriptToken& token) const;

private:
   const std::string& source_;
   std::vector<size_t> lines_;   ///< Where each line starts.
};

/// A source with some of its tokens, all with one text, replaced.
std::string replaced(const std::vector<ScriptToken>& tokens, const std::string& old_text, const std::string& text,
                     const std::string& source);

} // namespace jasper::script_uses
