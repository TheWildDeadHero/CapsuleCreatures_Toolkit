/// @file
/// Writes a compiled sequence as the C++ header the engine's tools/sequence_compiler.py makes of it.
#pragma once

#include <string>
#include <vector>

#include "sequences/sequence_compiler.h"

namespace jasper::sequence_source
{

/// @param symbol  what the sequence is called in the source
/// @return the header's lines, the last one empty
std::vector<std::string> write(const SequenceCompiler& sequence, const std::string& symbol = "kSequence");

} // namespace jasper::sequence_source
