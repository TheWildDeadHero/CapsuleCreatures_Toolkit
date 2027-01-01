/// @file
/// Previews an effect that changes a screen register on every line.
#pragma once

#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "asset_panels/frame_bar.h"
#include "assets/animation/scanline_effect.h"

namespace jasper
{

class ScanlinePanel : public AssetPanel
{
public:
   /// @name The keys of its controls
   ///@{
   static constexpr const char* kPicture = "picture";
   static constexpr const char* kTable = "table";
   static constexpr const char* kProblems = "problems";
   ///@}

   explicit ScanlinePanel(AssetSession& session);

   Node view() override;
   void stop() override;

private:
   Node settings();

   /// A setting that only tables of one source have.
   Node field(const std::string& label, int& held, int lowest, int highest, const char* source);
   Node frame_view();
   bool is_scroll() const;
   std::string meaning(int value) const;

   /// The values as a curve, a line of the screen for each row.
   PixelImage plot(const std::vector<int>& table) const;
   void make();

   ScanlineLimits limits_;
   ScanlineEffect effect_;
   std::vector<std::vector<int>> tables_;
   std::vector<std::string> problems_;
   int frames_;
   FrameBar bar_;
};

} // namespace jasper
