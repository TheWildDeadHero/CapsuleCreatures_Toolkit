/// @file
/// Tools of the map editor for what lies on a map besides its tiles, such as events, with marks that show it.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <unordered_map>
#include <vector>

#include "compilers/colors.h"
#include "panels/node.h"
#include "worlds/map_format.h"

namespace jasper
{

class MapSession;

/// What is drawn over a cell of the map.
struct MapMark
{
   Rgb color;
   float opacity;           ///< How much of the map the color covers, 0 to 1.
   std::string text = {};

   bool operator==(const MapMark&) const = default;
};

using MapMarks = std::unordered_map<Cell, MapMark, CellHash>;

class MapExtra
{
public:
   virtual ~MapExtra() = default;

   /// Its name in the program.
   virtual std::string id() const = 0;

   /// The name of its button and of its marks.
   virtual std::string title() const = 0;
   virtual std::string tip() const = 0;

   /// Whether it works along a drag, or in a rectangle with Shift held; else on the cell clicked.
   virtual bool takes_drags() const = 0;

   /// Its settings, shown while it is in use.
   /// @param changed  called after a change of one
   virtual Node settings(std::function<void()> changed) = 0;

   /// Works on the cells of a stroke, as one undo step.
   virtual void apply(const std::vector<Cell>& cells, MapSession& session) = 0;

   /// What is drawn over the cells of the map shown.
   virtual MapMarks marks(const MapSession& session) const = 0;

   /// What it knows of a cell, for the line under the map, or nothing.
   virtual std::optional<std::string> describe(Cell cell, const MapSession& session) const = 0;
};

} // namespace jasper
