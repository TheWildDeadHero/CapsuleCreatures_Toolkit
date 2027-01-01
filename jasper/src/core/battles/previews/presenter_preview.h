/// @file
/// How the presenters of a party come and go, as the engine shows them.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

/// Where a presenter's picture is at a frame.
struct PresenterPlace
{
   int frame;
   int x;                              ///< Of its upper left corner.
   int y;
   int weight;                         ///< From 0 (gone) to presenter_previews::kOpaque.

   bool operator==(const PresenterPlace&) const = default;
};

namespace presenter_previews
{

inline constexpr int kFoeSide = 1;
inline constexpr int kScreenWidth = 240;
inline constexpr int kScreenHeight = 160;
inline constexpr int kOpaque = 16;

/// @name When presenters move
///@{
inline constexpr const char* kEnter = "enter";
inline constexpr const char* kExit = "exit";
inline constexpr const char* kReturn = "return";

const std::vector<std::string>& cues();
///@}

using Size = std::pair<int, int>;

/// Where a side's presenters stand; throws DocumentError.
/// @param format  nothing for the first
std::pair<int64_t, int64_t> stand(const BattleProject& project, const std::optional<std::string>& format = {},
                                  int side = kFoeSide);

/// A text with the game's words and the party's name; throws DocumentError.
std::string text_of(const BattleProject& project, const std::string& text, const std::string& party);

/// What a battle with a party starts with, line by line; throws DocumentError.
std::vector<std::string> intro(const BattleProject& project, const std::string& party,
                               const std::optional<std::string>& format = {}, int side = kFoeSide);

/// What moves.
struct Motion
{
   std::optional<std::string> format = {};
   int side = kFoeSide;
   std::string cue = kEnter;
   Size size = {};                     ///< The picture's width and height.
};

/// A presenter's places over the frames of a motion; throws DocumentError.
std::vector<PresenterPlace> track(const battles::BattleInfo& battle, const std::string& presenter,
                                  const Motion& motion);

/// The size of each sprite of the game's assets, as the console draws it.
std::map<std::string, Size> sprite_sizes(const BattleProject& project);

} // namespace presenter_previews

} // namespace jasper::battle_edits
