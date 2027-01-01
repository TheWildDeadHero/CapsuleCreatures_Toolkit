/// @file
/// Writes compiled assets as the C++ table the engine is built with.
#pragma once

#include <string>

#include "compilers/assets/asset_records.h"

namespace jasper::asset_source
{

/// The source of a table.
/// @param file_name  the manifest's file name
std::string write(const std::string& file_name, const CompiledAssets& assets);

/// Bytes of graphics in the ROM.
size_t graphics_bytes(const CompiledAssets& assets);

} // namespace jasper::asset_source
