/// @file
/// The menus of text box styles, tried with options and keys.
#pragma once

#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "asset_panels/frame_bar.h"
#include "asset_panels/style_texts.h"
#include "assets/menus/menu_preview.h"
#include "assets/menus/menu_run.h"
#include "assets/menus/menu_styles.h"

namespace jasper
{

class MenuStylePanel : public AssetPanel
{
public:
   /// @name The keys of its controls
   ///@{
   static constexpr const char* kStyles = "styles";
   static constexpr const char* kItems = "items:";   ///< Followed by the style's key.
   static constexpr const char* kChecks = "checks";
   static constexpr const char* kSummary = "summary";
   static constexpr const char* kPicture = "picture";
   ///@}

   explicit MenuStylePanel(AssetSession& session);

   Node view() override;
   void documents_changed() override;
   void stop() override;

private:
   /// The style shown, or null.
   const json::Object* style() const;

   bool change(const std::string& label, const std::function<void()>& edits) const;
   void set_value(const std::string& name, const json::Value& value) const;
   void set_preview(const std::string& name, const json::Value& value) const;

   Node list_view();
   Node form(const json::Object& shown, bool is_on) const;
   Node field(const json::Object& shown, const MenuSetting& setting, const std::string& remark) const;
   Node cancel_keys(const json::Object& shown, const std::string& remark) const;
   Node preview(const json::Object& shown, bool is_on);
   Node options_view(const MenuPreview& given);
   Node keys_view(const MenuPreview& given) const;
   Node key_buttons(const MenuPreview& given) const;
   Node picture() const;

   /// Runs the menu again, and shows how it ends.
   void try_menu();

   std::optional<StyleTexts> texts_;
   std::string key_;                            ///< Empty: none.
   std::optional<std::string> items_text_;      ///< The options being typed.
   std::shared_ptr<const CompiledFont> font_;
   std::optional<MenuRun> run_;
   std::string problem_;
   FrameBar bar_;
};

} // namespace jasper
