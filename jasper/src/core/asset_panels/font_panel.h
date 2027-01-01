/// @file
/// Proportional fonts: glyphs painted by hand, their widths, and the font's metrics.
#pragma once

#include <filesystem>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "assets/fonts/font_edits.h"

namespace jasper
{

class FontPanel : public AssetPanel
{
public:
   /// @name The keys of its controls
   ///@{
   static constexpr const char* kGlyphs = "glyphs";
   static constexpr const char* kCanvas = "canvas";
   ///@}

   explicit FontPanel(AssetSession& session);

   Node view() override;
   void documents_changed() override;
   Document* own_document() override;

private:
   using Rows = std::vector<std::string>;

   Node glyph_list(Node choice);
   Node glyph_editor();
   Node canvas(const font_edits::Glyph& glyph);
   Node settings();
   Node metric(const std::string& label, const std::string& name, int64_t missing, int highest);
   Node preview() const;

   /// The glyph shown, or null.
   const font_edits::Glyph* glyph() const;

   bool edit_font(const std::string& label, const std::function<void()>& change) const;

   /// Paints with the mouse; the stroke becomes one edit when the button is let go.
   void paint(const font_edits::Glyph& glyph, const PictureEvent& event);
   void ask_glyph();

   std::vector<asset_tables::FontFile> fonts_;   ///< The fonts the manifest and its tables name.
   std::filesystem::path path_;                  ///< The font shown; empty: none.
   std::shared_ptr<Document> font_;              ///< Null: none, or it cannot be read.
   std::string problem_;                         ///< Why the font cannot be read.
   std::vector<font_edits::Glyph> glyphs_;
   std::vector<std::shared_ptr<const PixelImage>> pictures_;   ///< Of the glyphs.
   std::string key_;                             ///< The glyph shown; empty: none.
   int value_ = 1;                               ///< What is painted.
   std::string sample_ = "The quick brown fox jumps over the lazy dog.";
   std::optional<Rows> stroke_;                  ///< The glyph being painted, until the button is let go.
   std::shared_ptr<LivePart> canvas_part_ = std::make_shared<LivePart>();
};

} // namespace jasper
