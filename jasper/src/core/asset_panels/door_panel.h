/// @file
/// The doors of a manifest: their cells, frames, timing and sounds, and a preview on a world's map.
#pragma once

#include <array>
#include <functional>
#include <map>
#include <memory>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "asset_panels/door_preview.h"
#include "assets/doors/door_edits.h"

namespace jasper
{

class DoorPanel : public AssetPanel
{
public:
   /// @name The keys of its controls
   ///@{
   static constexpr const char* kDoors = "doors";
   static constexpr const char* kEntries = "entries";
   static constexpr const char* kSteps = " steps";   ///< After door_assets::kOpen or kClose.
   static constexpr const char* kError = "error";
   static constexpr const char* kSoundProblems = "sound problems";
   ///@}

   explicit DoorPanel(AssetSession& session);

   Node view() override;
   void documents_changed() override;
   void stop() override;

private:
   using Steps = std::vector<door_assets::Step>;

   /// The door shown, or null.
   const json::Object* door() const;

   void pick(const std::string& key);

   /// Changes the door shown.
   bool change(const std::string& label, const std::function<void(DoorEdits& edits)>& edit_door) const;

   /// A change for a number field.
   template <typename Number>
   std::function<void(int64_t)> setter(const std::string& label,
                                       void (DoorEdits::*set)(const std::string&, Number)) const;

   Node door_list();
   Node form(const json::Object& shown);
   Node sheet(const json::Object& shown) const;
   Node loading(const json::Object& shown) const;
   Node sound(const std::string& label, const json::Object& shown, const char* which) const;
   Node entries(const json::Object& shown);
   Node steps(const json::Object& shown, const std::string& which, const std::string& label);

   void set_steps(const std::string& which, const std::optional<Steps>& steps,
                  const std::string& label = "Door steps") const;
   void edit_step(const std::string& which, const Steps& steps, size_t row, bool is_frame,
                  const std::string& text) const;

   void ask_new();
   void ask_rename();

   std::string key_;   ///< Empty: none.
   size_t entry_frame_ = 0;
   std::map<std::string, int> picked_steps_;
   AssetReport report_;
   std::shared_ptr<const CompiledDoor> compiled_;
   std::vector<std::string> sound_problems_;
   DoorPreview preview_;
};

} // namespace jasper
