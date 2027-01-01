/// @file
/// Reads and writes manifest files in the Python editor's layout: any object or array that fits on one line stays on
/// one line, the rest is indented. A file saved by either editor is byte for byte the same.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <string_view>

#include "json/value.h"

namespace jasper::json
{

/// Lines longer than this (in characters) are broken up.
inline constexpr size_t kLineWidth = 110;

/// Indent per level.
inline constexpr std::string_view kIndent = "  ";

/// Parses JSON text; throws JsonError when it is none.
Value parse(std::string_view text);

/// Reads a manifest file, which must hold an object.
Object load(const std::filesystem::path& path);

/// A value in the manifests' layout (no line end after it).
std::string format(const Value& value);

/// A value on one line.
std::string format_flat(const Value& value);

/// A value in the layout of scripts manifests: every entry on its own line, plain (ASCII) characters only.
std::string format_plain(const Value& value);

/// A value in the layout of the files the engine's tools write: every entry on its own line.
std::string format_as_tools(const Value& value);

/// A layout with every entry on its own line, or with everything on one line, as Python's json module writes it.
struct Layout
{
   std::optional<size_t> indent;   ///< Spaces for each level; nothing: all on one line.
   bool is_ascii;                  ///< Whether other characters are escaped.

   bool operator==(const Layout&) const = default;
};

/// A value in one of these layouts.
std::string format_in(const Value& value, const Layout& layout);

/// The layout of a file's text when it is one of these, or nothing. A tool's file saved in its own layout differs only
/// where it was changed.
/// @param value  what the text holds
std::optional<Layout> layout_of(std::string_view text, const Value& value);

/// Writes a manifest file through a temporary one, so a failed write never leaves half a manifest behind. Missing
/// folders are created.
/// @param layout  the file's own layout, or nothing for the manifests'
void save(const std::filesystem::path& path, const Value& value, const std::optional<Layout>& layout = std::nullopt);

/// A decimal as Python writes it: the shortest text that reads back the same.
std::string number_text(double number);

/// A value as Python's repr() shows it. The compilers' messages quote values this way, so both editors report a broken
/// manifest in the same words.
std::string repr(const Value& value);

/// A text as it is, anything else as repr() shows it: a value inside a message.
std::string words(const Value& value);

} // namespace jasper::json
