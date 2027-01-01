/// @file
/// Compiles a text box on its own, and tells which fonts it names and may name.
#pragma once

#include <filesystem>
#include <map>
#include <string>
#include <vector>

#include "compilers/assets/asset_records.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper::text_box_fonts
{

/// The kind of a text box asset.
inline constexpr const char* kKind = "text_box";

/// Compiles a text box; throws DocumentError.
/// @param folder  the manifest's folder
CompiledTextBox compile(const json::Object& box, const std::filesystem::path& folder);

/// The fonts for a text's font controls, by number.
std::map<int, std::string> control_fonts(const json::Object& box);

/// The keys of the fonts a text box names, its own font first.
std::vector<std::string> named(const json::Object& box);

/// The keys of the font assets a manifest has, those of included manifests too.
std::vector<std::string> known(const Document& manifest);

} // namespace jasper::text_box_fonts
