/// @file
/// The tile animations of a tileset: their frames, their timing, and the places that show them.
#pragma once

#include <chrono>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "compilers/tileset.h"
#include "json/value.h"
#include "panels/panel.h"
#include "tilesets/tile_animation_edits.h"

namespace jasper
{

class TilesetPanel;

class TileAnimationPanel : public Panel
{
public:
   /// @name Keys of the panel's controls
   ///@{
   static constexpr const char* kList = "animation list";
   static constexpr const char* kTargets = "targets";
   static constexpr const char* kPreview = "animation preview";
   ///@}

   /// @param owner  the tileset editor it is part of
   explicit TileAnimationPanel(TilesetPanel& owner);

   Node view() override;

   /// Stops the preview.
   void stop();

private:
   using Clock = std::chrono::steady_clock;

   std::vector<const json::Object*> animations() const;

   /// The chosen animation as compiled, or null.
   const TileAnimation* compiled() const;

   /// @name Playing
   ///@{

   /// Screen frames since it started, 0 while it does not play.
   int time() const;
   void play();
   void step();
   ///@}

   /// @name Changing
   ///@{
   void add();
   void remove();
   void set(const std::string& key, const json::Value& value);

   /// A shorter period also shortens a phase that would lie past it.
   void set_period(int64_t period, const json::Value& phase);
   void set_first(const std::string& text, const std::string& key);
   void set_phase(const std::string& text, int64_t period);
   void change_target(int row, int column, const std::string& text, const std::string& key);
   void remove_target();
   void use_targets(bool is_on);

   /// Runs a change of the chosen animation.
   void change(const std::string& label, const std::function<void(json::Object&, int)>& work);
   ///@}

   Node form(const json::Object& animation);
   Node targets_view(const json::Object& animation, const std::string& key);
   Node preview(const json::Object& animation);

   TilesetPanel& owner_;
   int chosen_ = 0;
   int picked_target_ = -1;

   /// While it plays: when it started, and the next step.
   std::optional<Clock::time_point> started_;
   std::shared_ptr<WaitingWork> waiting_;
};

} // namespace jasper
