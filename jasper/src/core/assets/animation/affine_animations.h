/// @file
/// Files of affine animations (capsule.affine-anims/1): how sprites scale and turn.
#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper
{

/// A command of an affine animation as the engine stores it.
struct AffineCommand
{
   /// @name What the first number of a command that is no frame is
   ///@{
   static constexpr int kLoop = 0x7FFD;
   static constexpr int kJump = 0x7FFE;
   static constexpr int kEnd = 0x7FFF;
   ///@}

   int a = 0;   ///< The x scale's change, or the command's type.
   int b = 0;   ///< The y scale's change, or the command's number.
   int c = 0;   ///< The turn, in 256ths.
   int d = 0;   ///< The frames.
};

namespace affine_animations
{

inline constexpr const char* kSchema = "capsule.affine-anims/1";

/// How the files' names end.
inline constexpr const char* kFileEnding = ".affine.json";

/// @name The kinds of commands
///@{
inline constexpr const char* kFrame = "frame";
inline constexpr const char* kLoop = "loop";
inline constexpr const char* kJump = "jump";
inline constexpr const char* kEnd = "end";
///@}

const std::vector<std::string>& kinds();

/// The fields of a kind of command.
const std::vector<std::string>& fields_of(const std::string& kind);

/// A new command of a kind, everything 0.
json::Object new_command(const std::string& kind);

/// A new file's content: three animations to start from.
json::Object sample();

/// A command as the engine stores it; throws DocumentError when a value does not fit.
AffineCommand compile(const json::Value& value);

/// The commands of an animation.
std::vector<AffineCommand> compile_all(const json::Object& animation);

/// What is wrong with a file's content.
std::vector<std::string> check(const json::Object& data);

/// The animations as a C++ header; throws DocumentError when the content has mistakes.
/// @param source  the file's name for a remark, or empty
std::string export_header(const json::Object& data, const std::string& source = {});

/// Writes a text file unless it holds the text already.
/// @return whether it was written
bool write_if_changed(const std::filesystem::path& path, const std::string& text);

} // namespace affine_animations

} // namespace jasper
