/// @file
/// The world's plots: ground that things grow on.
#pragma once

#include <array>
#include <cstdint>
#include <functional>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper
{

struct Plots
{
   /// Who keeps the plots' state: the engine, or the game's own code.
   static constexpr std::array<const char*, 2> kStorages = {"engine", "game"};

   /// A kind of plot.
   struct Kind
   {
      std::string id;
      int stages;
      bool needs_water;
      int ripe_hours;
      int regrow;
      bool replants;
      uint32_t sprite;   ///< Its sprite's key, or 0.
   };

   /// Something that grows.
   struct Crop
   {
      std::string id;
      int item;          ///< The item's number, from 1.
      int kind;          ///< The plot type's place in the list.
      int stage_hours;
      int least;
      int most;
      uint32_t sprite;
   };

   /// A map object that is a plot.
   struct Place
   {
      int map;            ///< The map's index.
      int object;         ///< The object's index on it.
      int kind;
      int start;          ///< The crop it starts with, from 1, or 0.
      std::string name;   ///< Its name, or an empty text.
   };

   int storage;   ///< The place of who keeps the state in kStorages.
   std::vector<Kind> kinds;
   std::vector<Crop> crops;
   std::vector<Place> places;

   /// What the plots refer to.
   struct Known
   {
      std::vector<std::string> maps;                              ///< The world's maps.
      std::map<std::string, std::vector<std::string>> objects;    ///< Each map's object names, in their order.

      /// The battle data's item names, asked for when a crop names one; nothing without battle data.
      std::function<std::optional<std::vector<std::string>>()> items;
   };

   /// The world's plots, or nothing without any; throws ManifestError.
   static std::optional<Plots> read(const json::Object& world, const Known& known);
};

} // namespace jasper
