/// @file
/// Who may walk where: the world's movement modes (vehicle classes), what the ground does (behaviors), and the levels a
/// cell can be on (elevations). Each read() throws ManifestError where the engine's world compiler refuses the world.
#pragma once

#include <array>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "json/value.h"

namespace jasper
{

/// A way of moving, such as walking or surfing.
struct VehicleClass
{
   static constexpr int kMaxClasses = 8;
   static constexpr std::array<int, 4> kSpeeds = {1, 2, 4, 8};
   static constexpr int kDefaultWalk = 1;
   static constexpr int kDefaultRun = 2;
   static constexpr int kMaxFirstAnimation = 255;
   static constexpr int kAnimationSet = 4;        ///< Animations of a set: down, up, left, right.
   static constexpr int kMaxTurnFrames = 255;
   static constexpr const char* kOnFoot = "foot";   ///< The only class of a world that lists none.

   std::string name;
   int walk;   ///< Pixels per frame.
   int run;    ///< Pixels per frame.
   bool can_run;
   int first_animation;                                ///< The first of its walking animations.
   std::optional<std::vector<std::string>> passable;   ///< The behaviors it may enter, or nothing for all.
   bool dismounts;                                     ///< Whether the walker leaves it on ground it cannot enter.
   int turn_frames;                                    ///< Frames a turn on the spot takes.
   bool bumps;
   bool keeps_moving;

   /// The world's classes; the first is on foot.
   static std::vector<VehicleClass> read(const json::Object& world);

   /// Their names, in class order, unchecked; an entry without one gives an empty text.
   static std::vector<std::string> names(const json::Object& world);
};

/// What a cell's ground does to the walker.
struct Behavior
{
   /// What ground may do, in the engine's order.
   static constexpr std::array<std::string_view, 5> kKinds = {"none", "slide", "ledge", "push", "counter"};

   std::string name;
   int classes;     ///< A bit for each vehicle class that may enter.
   int kind;        ///< Its place in kKinds.
   int direction;   ///< The way a ledge or push goes.
   int walls;       ///< A bit for each direction that is walled.

   /// Whether a kind goes one way.
   static bool is_directed(std::string_view kind);

   /// The world's behaviors; the first is "normal".
   static std::vector<Behavior> read(const json::Object& world, const std::vector<VehicleClass>& vehicles);
};

/// One of the world's sixteen levels.
struct Elevation
{
   static constexpr int kCount = 16;
   static constexpr int kDefaultPriority = 2;
   static constexpr const char* kAll = "all";
   static constexpr const char* kSame = "same";
   static constexpr const char* kTake = "take";
   static constexpr const char* kKeep = "keep";

   std::string name;
   int meets;      ///< A bit for each level it meets.
   bool keeps;     ///< Whether arriving on it keeps the walker's own level.
   int priority;   ///< The background priority its sprites get.

   /// The levels of a world that names none, as its manifest would: the first meets all, the last is a bridge.
   /// @param priorities  their sprite priorities (empty: the usual one)
   static json::Array defaults(const std::vector<int>& priorities = {});

   /// The world's levels.
   static std::vector<Elevation> read(const json::Object& world);
};

/// A bit for each name of a list, by its place among the known ones; nothing when it is no list or names another.
std::optional<int> name_mask(const json::Value& value, const std::vector<std::string>& known);

} // namespace jasper
