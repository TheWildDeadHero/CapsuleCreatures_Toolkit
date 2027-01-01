/// @file
/// Text assets: the text, what of it does not fit or encode, and how it looks on the screen.
#pragma once

#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"

namespace jasper
{

class TextPanel : public AssetPanel
{
public:
   /// @name The keys of its controls; a text's key is followed by its asset's
   ///@{
   static constexpr const char* kTexts = "texts";
   static constexpr const char* kText = "text ";
   static constexpr const char* kPreview = "preview";
   ///@}

   explicit TextPanel(AssetSession& session);

   Node view() override;
   void documents_changed() override;

private:
   /// The texts that are not of the credits.
   std::vector<std::string> keys() const;

   Node text_list();
   Node editor(const std::string& text);
   Node preview(const std::string& text);
   void set_text(const std::string& key, const std::string& text);
   void ask_new();
   void ask_rename();

   std::string key_;   ///< Empty: none.
   size_t layout_ = 0;
};

} // namespace jasper
