/// @file
/// Tells which engine modules a linked GBA program is made of, from the listing of its symbols that the build writes
/// (`nm -S --defined-only`). The engine's own copy of these rules is tools/usage.py; both must agree.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

namespace jasper::linked_symbols
{

/// The scopes of a mangled name from the outside in, the named thing last; anonymous namespaces are left out. None for
/// a name that is not mangled.
std::vector<std::string> scopes_of(std::string_view name);

/// The engine module a symbol belongs to, or nothing.
/// @param modules  the engine's modules
std::optional<std::string> module_of(std::string_view name, const std::vector<std::string>& modules);

/// The bytes every module links; what belongs to none counts as "other".
std::map<std::string, int64_t> bytes_by_module(const std::string& listing, const std::vector<std::string>& modules);

} // namespace jasper::linked_symbols
