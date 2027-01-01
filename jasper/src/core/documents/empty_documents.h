/// @file
/// What a new file of each schema starts with.
#pragma once

#include <string_view>

#include "json/value.h"

namespace jasper::empty_documents
{

/// Whether a schema is one of the editor's own.
bool knows(std::string_view schema);

/// The empty content of a schema; throws DocumentError for an unknown one.
json::Object of(std::string_view schema);

} // namespace jasper::empty_documents
