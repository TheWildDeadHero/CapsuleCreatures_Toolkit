/// @file
/// Shows a door's frames on a map of a world, or alone, and plays its steps.
#pragma once

#include <chrono>
#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "asset_panels/asset_session.h"
#include "compilers/assets/asset_records.h"
#include "panels/panel.h"
#include "world_edits/door_edits.h"
#include "worlds/world.h"

namespace jasper
{

class DoorPreview : public Panel
{
public:
   /// @name The keys of its controls
   ///@{
   static constexpr const char* kPicture = "picture";
   static constexpr const char* kWhere = "where";
   ///@}

   /// @param session  the open manifest, which must outlive this
   explicit DoorPreview(AssetSession& session);

   /// Shows another door, or the same one after a change.
   /// @param door  the compiled door, or null
   void show(const std::string& key, std::shared_ptr<const CompiledDoor> door);

   /// Goes back to the last frame, for another door.
   void forget_frame();

   /// Plays steps once.
   /// @param frames  the frame of each display frame, as door_assets::timeline() gives them
   void play(const std::vector<json::Value>& frames);

   /// Stops, and lets go of the world.
   void stop();

   Node view() override;

private:
   using Frame = std::optional<size_t>;   ///< Nothing: the closed door.

   void offer_worlds();
   void open_world(const std::filesystem::path& path);

   /// Looks for a cell with the door, once per door and world.
   void locate();
   void pick_world(const std::filesystem::path& path);
   void find_cell(bool is_quiet);
   std::string text_of(const door_edits::DoorCell& cell) const;
   Node place(const std::string& label, int Cell::*axis);
   Node frame_choice();
   Node picture() const;

   void wait();
   void tick();
   void stop_playing();

   AssetSession& session_;
   std::string key_;
   std::shared_ptr<const CompiledDoor> door_;
   std::vector<std::filesystem::path> worlds_;
   std::filesystem::path picked_;         ///< The world the user chose (empty: none).
   bool is_alone_ = false;
   std::unique_ptr<World> world_;         ///< Null: the door is shown alone.
   std::filesystem::path world_path_;
   std::string map_;
   Cell anchor_{};
   std::string where_;
   std::string located_;                  ///< The door and world a cell was looked for in.
   Frame frame_;
   bool is_last_frame_ = true;
   std::vector<Frame> timeline_;          ///< Empty: the chosen frame shows.
   size_t played_ = 0;                    ///< The place in the steps that shows.
   std::shared_ptr<WaitingWork> timer_;   ///< Null while nothing plays.
   std::chrono::steady_clock::time_point started_;
   std::shared_ptr<LivePart> part_ = std::make_shared<LivePart>();
};

} // namespace jasper
