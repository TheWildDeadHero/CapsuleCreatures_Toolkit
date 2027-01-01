/// @file
/// Banks of animation scripts as the editor shows them.
#pragma once

#include <filesystem>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/animation/anim_bank.h"

namespace jasper
{

/// How long the visuals of a symbol live. The game's code decides that; the user tells the editor.
struct AnimLifetime
{
   /// Frames when nothing is said.
   static constexpr int kDefault = 30;

   int frames = kDefault;            ///< Frames, when no argument says it.
   std::optional<int> from_arg = {}; ///< The argument that holds the frames.
   int offset = 0;                   ///< Added to the argument.

   /// The frames of a visual made with some arguments.
   int frames_for(const std::vector<int>& args) const;
};

/// Lifetimes by symbol.
using AnimLifetimes = std::map<std::string, AnimLifetime>;

namespace anim_scripts
{

/// @name The rows of a timeline
///@{
inline constexpr const char* kSprites = "sprites";
inline constexpr const char* kTasks = "tasks";
inline constexpr const char* kSound = "sound";
inline constexpr const char* kLayers = "bg";
inline constexpr const char* kControl = "control";
inline constexpr const char* kGame = "game";
///@}

const std::vector<std::string>& lanes();

/// The lifetimes of the engine sandbox's visuals.
const AnimLifetimes& sample_lifetimes();

/// The bank of the engine's sandbox.
std::filesystem::path sample(const std::filesystem::path& engine);

/// The lane of a command.
std::string lane_of(const AnimCommand& command);

/// Opens a bank, or the text of one; throws ManifestError when it can't be read.
AnimBank load(const std::filesystem::path& path);

/// A command's operands as text.
std::string text_of(const AnimBank& bank, const AnimCommand& command);

/// An address as listings show it.
std::string address_text(int64_t address);

} // namespace anim_scripts

} // namespace jasper
