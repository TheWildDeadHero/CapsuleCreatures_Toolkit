/// @file
/// The credits: pages of a heading and names, imported from and exported to text files.
#pragma once

#include <functional>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "assets/texts/credits_text.h"

namespace jasper
{

class CreditsPanel : public AssetPanel
{
public:
   /// @name The keys of its controls; those of a page's texts are followed by its place
   ///@{
   static constexpr const char* kPages = "pages";
   static constexpr const char* kHeading = "heading ";
   static constexpr const char* kNames = "names ";
   ///@}

   explicit CreditsPanel(AssetSession& session);

   Node view() override;
   void documents_changed() override;

private:
   using Pages = std::vector<credits_text::Page>;

   Pages pages() const;
   Node page_list(const Pages& all);
   Node fields(const credits_text::Page* page);
   void set_page(size_t place, const std::function<void(credits_text::Page&)>& change);

   /// Changes the list of pages.
   /// @param next  the place of the page shown afterwards
   void rearrange(const std::string& label, const std::function<void(Pages&)>& change, size_t next);
   void move_page(int delta);
   void ask_import();
   void ask_export();

   std::string prefix_ = credits_text::kPrefix;
   size_t place_ = 0;
};

} // namespace jasper
