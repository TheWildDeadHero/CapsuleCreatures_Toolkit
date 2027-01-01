/// @file
/// The GBA memory tab: a build folder's link settings and the memory its programs use.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "project/build_memory.h"
#include "project_panels/build_folder_panel.h"

namespace jasper
{

class BuildMemoryPanel : public BuildFolderPanel
{
public:
   /// @name Keys of its controls
   ///@{
   static constexpr const char* kChecks = "checks";
   static constexpr const char* kReserve = "reserve";
   static constexpr const char* kHasArena = "has arena";
   static constexpr const char* kArena = "arena";
   static constexpr const char* kPrograms = "programs";
   ///@}

   using BuildFolderPanel::BuildFolderPanel;

   Node view() override;

protected:
   void read() override;

private:
   Node link_settings();
   Node report();

   /// The screen arena the game asks for.
   std::optional<int64_t> game_arena() const;

   /// Writes one of the folder's settings.
   /// @param name   its name in the cache
   /// @param shown  its new value, for the status bar
   void set(const std::string& name, const std::string& shown,
            const std::function<void(const std::filesystem::path&)>& change);
   void read_programs();
   void open_log();

   std::optional<build_memory::Settings> settings_;

   /// Why the folder's settings could not be read, or empty.
   std::string problem_;
   build_memory::Reports reports_;
   int selected_ = 0;
};

} // namespace jasper
