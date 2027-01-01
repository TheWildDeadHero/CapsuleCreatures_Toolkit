/// @file
/// Paints encounter cells, and marks them by the slot whose tables they roll.
#pragma once

#include <string>
#include <vector>

#include "editing/map_extra.h"

namespace jasper
{

class EncounterTool : public MapExtra
{
public:
   /// The name of the tool.
   static constexpr const char* kId = "encounters";

   std::string id() const override;
   std::string title() const override;
   std::string tip() const override;
   bool takes_drags() const override;
   Node settings(std::function<void()> changed) override;
   void apply(const std::vector<Cell>& cells, MapSession& session) override;
   MapMarks marks(const MapSession& session) const override;
   std::optional<std::string> describe(Cell cell, const MapSession& session) const override;

private:
   /// The slot painted.
   int slot_ = 0;

   /// False: it takes encounters off.
   bool does_paint_ = true;
};

} // namespace jasper
