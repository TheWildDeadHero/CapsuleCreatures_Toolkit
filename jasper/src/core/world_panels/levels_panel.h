/// @file
/// The Levels tab: the world's elevation levels.
#pragma once

#include "world_panels/world_panel.h"

namespace jasper
{

class LevelsPanel : public WorldPanel
{
public:
   using WorldPanel::WorldPanel;

   /// The key of its table.
   static constexpr const char* kTable = "levels";

   Node view() override;

private:
   void set(int level, int column, const std::string& text);

   int selected_ = -1;
};

} // namespace jasper
