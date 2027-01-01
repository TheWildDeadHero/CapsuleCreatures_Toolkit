/// @file
/// The engine's text codes (capsule::text) and the markup that stands for them.
#pragma once

#include <map>
#include <string>
#include <string_view>
#include <vector>

namespace jasper::text_format
{

/// @name Codes
///@{
inline constexpr int kMaxGlyphCode = 0xF9;   ///< The highest glyph code.
inline constexpr int kPrompt = 0xFA;         ///< Wait for a button, then continue.
inline constexpr int kPageBreak = 0xFB;      ///< Wait for a button, then clear the box.
inline constexpr int kControl = 0xFC;        ///< Control escape: the next byte names the control.
inline constexpr int kPlaceholder = 0xFD;    ///< Placeholder escape: the next byte names the argument.
inline constexpr int kNewline = 0xFE;        ///< Continue on the next row.
inline constexpr int kEnd = 0xFF;            ///< End of the text.
inline constexpr int kSpace = 0x20;          ///< The code every page gives the space.
inline constexpr int kDigitZero = 0x30;      ///< The code every page gives the digit 0; the others follow it.
///@}

/// Each placeholder's argument, by name.
using Arguments = std::map<std::string, int>;

/// The placeholders of battle texts.
const Arguments& battle_placeholders();

/// Most field placeholders a game declares (an argument of 0xFF would read as the end).
inline constexpr int kFirstFieldArgument = 0x80;
inline constexpr int kLastFieldArgument = 0xFE;
inline constexpr int kMaxFieldPlaceholders = kLastFieldArgument - kFirstFieldArgument + 1;

/// Most glyphs of a font that texts on background 3 can use.
inline constexpr int kSmallFontGlyphs = 96;

/// The controls of one code, by markup name.
const std::map<std::string, int>& simple_controls();

/// A control after the escape: its byte and the width of each argument, in bytes.
struct ControlCode
{
   int code;
   std::vector<int> widths;
};

/// The controls behind the escape, by markup name.
const std::map<std::string, ControlCode>& control_codes();

/// Codes of a control or placeholder before its arguments.
inline constexpr size_t kEscapeHead = 2;

/// The name of the control with a code; empty: there is none.
std::string control_name(int code);

/// A control's codes: the escape, its byte and its arguments, each little-endian in its width; throws ManifestError.
/// @param written  the arguments as the markup has them
std::vector<int> control(const std::string& name, const ControlCode& control, const std::string& written,
                         const std::string& where);

/// How many codes the thing at a position of a text takes: a control or a placeholder with what follows it, or one
/// code.
size_t length_at(const std::vector<int>& codes, size_t position);

/// The arguments of a game's own field placeholders; throws ManifestError.
Arguments field_placeholders(const std::vector<std::string>& names, const std::string& where = "placeholders");

/// Whether a text is a name in small letters, optionally with a part after a colon ("str:1").
bool is_name(std::string_view text, bool allows_part = false);

} // namespace jasper::text_format
