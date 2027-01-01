/// @file
/// See box_checks.h.
#include "assets/boxes/box_checks.h"

#include <algorithm>

#include "assets/boxes/box_picture.h"
#include "assets/boxes/box_settings.h"
#include "assets/boxes/box_style.h"
#include "assets/menus/menu_styles.h"
#include "assets/text_box_fonts.h"
#include "assets/texts/text_picture.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::box_checks
{

namespace
{

using Problems = std::vector<std::string>;

void check_fonts(const json::Object& style, const std::vector<std::string>& fonts, Problems& found)
{
   const json::Value& named = style.get("font");

   if (!named.is_truthy())
   {
      found.push_back("error: the style names no font (\"font\": a font asset of the manifest)");
   }
   else if (named.text() == nullptr || !contains(fonts, *named.text()))
   {
      found.push_back(message("error: font ", json::repr(named), " is no font asset of this manifest"));
   }

   for (const auto& [number, font] : text_box_fonts::control_fonts(style))
   {
      if (!contains(fonts, font))
      {
         found.push_back(message("error: Font control ", number, ": ", json::repr(font),
                                 " is no font asset of this manifest"));
      }
   }
}

void check_numbers(const json::Object& style, Problems& found)
{
   auto refuse = [&](bool is_wrong, const std::string& what)
   {
      if (is_wrong)
      {
         found.push_back("error: " + what);
      }
   };

   int64_t cells = static_cast<int64_t>(box_style::window(style, "width")) * box_style::window(style, "height");
   int64_t last_tile = box_style::window(style, "first_tile") + std::max<int64_t>(cells, 1) - 1;
   int layer = box_style::window(style, "bg");
   int bank = box_style::window(style, "palette_bank");
   int frame_bank = box_style::frame(style, "palette_bank");
   int last_bank = box_limits::kBanks - 1;
   int last_frame_tile = box_style::frame(style, "first_tile") + box_limits::kFrameParts - 1;

   refuse(cells > box_limits::kMaxTiles, message("the window covers ", cells, " cells; a window has ",
                                                 box_limits::kMaxTiles, " tiles (window::kMaxTiles)"));
   refuse(cells == 0, "the window has no cells");
   refuse(layer >= box_limits::kLayers, message("layer ", layer, ": there are ", box_limits::kLayers));
   refuse(bank > last_bank, message("palette bank ", bank, ": a map cell names 0-", last_bank));
   refuse(frame_bank > last_bank, message("frame palette bank ", frame_bank, ": 0-", last_bank));
   refuse(last_tile > box_limits::kLastTile, message("the window's tiles end at ", last_tile,
                                                     "; a map cell names tiles 0-", box_limits::kLastTile));
   refuse(last_frame_tile > box_limits::kLastTile, message("the frame's tiles end past ", box_limits::kLastTile));
}

void check_place(const json::Object& style, Problems& found)
{
   int right = box_style::window(style, "x") + box_style::window(style, "width");
   int bottom = box_style::window(style, "y") + box_style::window(style, "height");
   bool has_frame = !style.get(box_settings::kFrame).is_null();
   std::vector<box_picture::FrameCell> frame = has_frame ? box_picture::frame_cells(style)
                                                         : std::vector<box_picture::FrameCell>();
   auto does_leave = [&](int columns, int rows)
   {
      return std::ranges::any_of(frame, [&](const box_picture::FrameCell& c) { return c.x >= columns || c.y >= rows; });
   };

   if (right > box_limits::kMapCells || bottom > box_limits::kMapCells)
   {
      found.push_back(message("error: the window leaves the layer's ", box_limits::kMapCells, "x",
                              box_limits::kMapCells, " map"));
   }

   if (right > box_limits::kScreenColumns || bottom > box_limits::kScreenRows ||
       does_leave(box_limits::kScreenColumns, box_limits::kScreenRows))
   {
      found.push_back(message("warning: the box reaches past the ", box_limits::kScreenColumns, "x",
                              box_limits::kScreenRows, "-cell screen"));
   }

   if (does_leave(box_limits::kMapCells, box_limits::kMapCells))
   {
      found.push_back("error: the frame leaves the layer's map");
   }
}

/// Rows down to the lowest one any glyph draws in.
int drawn_rows(const CompiledFont& font)
{
   ptrdiff_t lowest = 0;

   for (const std::vector<uint8_t>& glyph : font.glyphs)
   {
      auto row_bytes = static_cast<ptrdiff_t>(glyph.size()) / font.cell_h;
      auto last = std::find_if(glyph.rbegin(), glyph.rend(), [](uint8_t pixels) { return pixels != 0; });
      lowest = std::max(lowest, (glyph.rend() - last + row_bytes - 1) / row_bytes);
   }

   return std::min(static_cast<int>(lowest), text_picture::glyph_rows(font));
}

void check_text(const json::Object& style, const CompiledFont& font, const std::filesystem::path& folder,
                Problems& found)
{
   int lines = box_style::window(style, "lines");
   int top = box_style::window(style, "top");
   int height = box_style::window(style, "height") * box_limits::kTile;
   int last_line = top + std::max(lines - 1, 0) * font.line_height;
   int lowest = last_line + drawn_rows(font);

   if (lowest > height)
   {
      found.push_back(message("warning: ", lines, " lines of ", font.line_height, " pixels from ", top,
                              " reach pixel row ", lowest, "; the window is ", height, " high (the last line is cut)"));
   }

   if (box_style::window(style, "left") >= box_style::window(style, "width") * box_limits::kTile)
   {
      found.push_back("error: the text starts past the window's right edge");
   }

   if (std::optional<CompiledArrow> arrow = box_style::compiled_arrow(style, folder);
       arrow && last_line + arrow->height > height)
   {
      found.push_back(message("warning: the arrow image (", arrow->height,
                              " rows) at the last line reaches past the window's ", height, " pixel rows (cut)"));
   }
}

} // namespace

std::vector<std::string> check(const json::Object& style, const std::filesystem::path& folder, const CompiledFont* font,
                               const std::optional<std::vector<std::string>>& fonts)
{
   Problems found;

   try
   {
      text_box_fonts::compile(style, folder);
   }
   catch (const DocumentError& e)
   {
      found.push_back(message("error: ", e.what()));
   }

   if (fonts)
   {
      check_fonts(style, *fonts, found);
   }

   check_numbers(style, found);
   check_place(style, found);

   if (font != nullptr)
   {
      check_text(style, *font, folder, found);
   }

   Problems menu = menu_styles::check(style, font);
   found.insert(found.end(), menu.begin(), menu.end());
   return found;
}

} // namespace jasper::box_checks
