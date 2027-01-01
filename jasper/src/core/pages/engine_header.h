/// @file
/// Reads what the engine's headers say about the members of a struct and the values of an enum.
#pragma once

#include <filesystem>
#include <map>
#include <string>
#include <vector>

namespace jasper::engine_header
{

/// The remark behind each member of a struct; none without the engine.
/// @param engine  the engine's folder; empty: there is none
/// @param header  the header below include/, such as "capsule/text/window.h"
std::map<std::string, std::string> remarks(const std::filesystem::path& engine, const std::string& header,
                                           const std::string& name);

/// The names of an enum's values, without the one that counts them; none without the engine.
std::vector<std::string> values(const std::filesystem::path& engine, const std::string& header,
                                const std::string& name);

/// The text of a header; empty without the engine.
std::string text_of(const std::filesystem::path& engine, const std::string& header);

} // namespace jasper::engine_header
