/// @file
/// The text box styles of the manifest: the window, its frame and colors, and how a text types in it.
#pragma once

#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "asset_panels/frame_bar.h"
#include "asset_panels/style_texts.h"
#include "assets/boxes/box_settings.h"
#include "assets/boxes/typing_run.h"

namespace jasper
{

class TextBoxPanel : public AssetPanel
{
public:
   /// @name The keys of its controls
   ///@{
   static constexpr const char* kStyles = "styles";
   static constexpr const char* kControlFonts = "control fonts";
   static constexpr const char* kColors = "colors";
   static constexpr const char* kFrameColors = "frame colors";
   static constexpr const char* kChecks = "checks";
   static constexpr const char* kSummary = "summary";
   static constexpr const char* kPicture = "picture";
   ///@}

   explicit TextBoxPanel(AssetSession& session);

   Node view() override;
   void documents_changed() override;
   void stop() override;

private:
   /// The style shown, or null.
   const json::Object* style() const;

   bool change(const std::string& label, const std::function<void()>& edits) const;

   Node list_view();

   /// @name The settings of a style
   ///@{
   Node form(const json::Object& shown);
   Node control_fonts(const json::Object& shown);
   Node settings(const json::Object& shown, const std::string& group, const std::string& title) const;
   Node field(const json::Object& shown, const BoxSetting& setting, const std::string& remark) const;
   Node window_colors(const json::Object& shown) const;
   Node frame_lines(const json::Object& shown) const;
   Node frame_colors(const json::Object& shown) const;
   Node arrow_view(const json::Object& shown) const;
   Node checks(const json::Object& shown) const;
   Node table_view();
   ///@}

   /// Changes a setting of the arrow's picture; an empty path takes the picture out.
   void set_arrow(const json::Object* arrow, const std::string& name, const json::Value& value) const;
   void set_arrow_steps(const json::Object* arrow, const std::string& text) const;

   Node preview();
   Node picture();

   /// Types the text again.
   void type();
   void type_again();

   /// Goes to the frame of the chosen wait.
   void show_wait();

   void ask_new(bool is_copy);
   void ask_rename();
   void move_old();
   void apply_to_table();

   std::optional<StyleTexts> texts_;
   std::string key_;                             ///< Empty: none.
   std::vector<std::string> fonts_;              ///< The keys of the fonts a style can name.
   int control_row_ = -1;
   int control_number_ = 0;
   std::string control_font_;
   std::filesystem::path table_path_;
   std::string text_;                            ///< The text typed, or the key of one.
   std::string keys_ = TypingOptions::kAdvance;
   size_t wait_ = 0;
   std::shared_ptr<const CompiledFont> font_;    ///< Null: the style has none that compiles.
   std::optional<TypingRun> run_;
   std::string problem_;
   FrameBar bar_;
};

} // namespace jasper
