/// @file
/// A presenter on the screen of a battle, played as the engine plays it.
#pragma once

#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battle_panels/battle_panel.h"
#include "battles/previews/presenter_preview.h"

namespace jasper::battle_edits::views
{

class PresenterStage
{
public:
   /// @param panel  the panel it is in, which must outlive it
   explicit PresenterStage(BattlePanel& panel);

   Node node(const BattleProject& battle, const std::string& name, const json::Object& entry);
   void stop();

private:
   /// Where the presenter is at a time, and what is said about it.
   using Frame = std::pair<PresenterPlace, std::string>;

   std::vector<Frame> track(const BattleProject& battle, const battles::BattleInfo& compiled, const std::string& name,
                            const json::Object& entry) const;
   void play(int count);
   void tick(int count);

   /// Keeps what a control is given, and starts over.
   template <typename T>
   std::function<void(const T&)> restarts(T& kept)
   {
      return [this, keep = panel_.keeps(kept)](const T& value)
      {
         stop();
         frame_ = 0;
         keep(value);
      };
   }

   BattlePanel& panel_;
   std::string cue_;
   std::string format_;
   int64_t side_ = presenter_previews::kFoeSide;
   int frame_ = 0;
   std::shared_ptr<WaitingWork> timer_;   ///< The next frame's, while it plays.
};

} // namespace jasper::battle_edits::views
