/// @file
/// See screen_plan.h.
#include "assets/screens/plans/screen_plan.h"

#include <algorithm>
#include <numeric>

#include "assets/screens/plans/plan_fields.h"
#include "assets/screens/plans/plan_limits.h"
#include "assets/screens/screen_colors.h"
#include "assets/screens/screen_graphics.h"
#include "assets/screens/screen_tiles.h"
#include "compilers/assets/sprite_compiler.h"
#include "compilers/images.h"

namespace jasper
{

namespace
{

/// A list of layers for each video mode.
using LayerTable = std::array<std::vector<int>, ScreenPlan::kModes>;

constexpr int kCells = screen_graphics::kRowCells;

/// Reads the fields of one item.
class Reader
{
public:
   Reader(const json::Object& item, const char* section) : item_(item), section_(section)
   {
   }

   int number(const char* key) const
   {
      return plan_fields::number(item_, section_, key);
   }

   bool is_on(const char* key) const
   {
      return plan_fields::is_on(item_, section_, key);
   }

   std::string text(const char* key) const
   {
      return plan_fields::text(item_, section_, key);
   }

private:
   const json::Object& item_;
   const char* section_;
};

template <typename ItemOf>
auto items_of(const json::Object& data, const char* section, const ItemOf& item_of)
{
   std::vector<decltype(item_of(data))> items;
   std::ranges::transform(data.objects(section), std::back_inserter(items),
                          [&](const json::Object* item) { return item_of(*item); });
   return items;
}

} // namespace

PlanLayer PlanLayer::of(const json::Object& item, int mode)
{
   Reader read(item, plan_fields::kLayers);
   PlanLayer layer = {
      .bg = read.number("bg"),
      .char_block = read.number("char_block"),
      .screen_block = read.number("screen_block"),
      .screen_size = std::clamp(read.number("screen_size"), 0, plan_limits::kMaxScreenSize),
      .priority = read.number("priority"),
      .first_tile = read.number("first_tile"),
      .tiles = read.text("tiles"),
      .tiles_offset = read.number("tiles_offset"),
      .tilemap = read.text("tilemap"),
      .tilemap_offset = read.number("tilemap_offset"),
      .is_shown = read.is_on("shown"),
      .scroll_x = read.number("scroll_x"),
      .scroll_y = read.number("scroll_y"),
      .is_later = read.is_on("later"),
      .is_set_to_8bpp = read.is_on("bpp8"),
      .is_affine = false,
   };
   layer.is_affine = ScreenPlan::is_affine(mode, layer.bg);
   return layer;
}

bool PlanLayer::is_8bpp() const
{
   return is_set_to_8bpp || is_affine;
}

int PlanLayer::bpp() const
{
   return is_8bpp() ? screen_tiles::kBpp8 : screen_tiles::kBpp4;
}

int PlanLayer::tile_bytes() const
{
   return screen_tiles::tile_bytes(bpp());
}

PlanSize PlanLayer::cells() const
{
   constexpr int kAffineBaseCells = 16;

   if (is_affine)
   {
      int side = kAffineBaseCells << screen_size;
      return {side, side};
   }

   bool is_wide = (screen_size & 1) != 0;
   bool is_tall = screen_size > 1;
   return {is_wide ? kCells + kCells : kCells, is_tall ? kCells + kCells : kCells};
}

int PlanLayer::map_bytes() const
{
   PlanSize size = cells();
   return size.w * size.h * (is_affine ? 1 : plan_limits::kEntryBytes);
}

int PlanLayer::cell_at(int x, int y) const
{
   PlanSize size = cells();
   int column = wrapped(x, size.w);
   int row = wrapped(y, size.h);
   int screen = row / kCells * (size.w / kCells) + column / kCells;
   return is_affine ? row * size.w + column : screen * kCells * kCells + row % kCells * kCells + column % kCells;
}

int PlanLayer::wrapped(int value, int size)
{
   return (value % size + size) % size;
}

PlanPalette PlanPalette::of(const json::Object& item)
{
   Reader read(item, plan_fields::kPalettes);
   bool is_for_sprites = read.text("target") == plan_fields::kSpriteColors;
   return {read.text("palette"), is_for_sprites, read.number("bank"), read.number("tag"), read.number("from_bank"),
           is_for_sprites ? 1 : read.number("banks")};
}

PlanWindow PlanWindow::of(const json::Object& item)
{
   Reader read(item, plan_fields::kWindows);
   return {read.text("name"), read.number("bg"), read.number("x"), read.number("y"), read.number("w"),
           read.number("h"), read.number("first_tile"), read.number("palette"), read.number("fill")};
}

int64_t PlanWindow::tiles() const
{
   return static_cast<int64_t>(w) * h;
}

PlanSheet PlanSheet::of(const json::Object& item)
{
   Reader read(item, plan_fields::kSheets);
   return {read.number("tag"), read.text("tiles"), read.number("reserve")};
}

PlanSprite PlanSprite::of(const json::Object& item, const PlanWords& words)
{
   constexpr int kMaxSize = 3;
   Reader read(item, plan_fields::kSprites);
   PlanSprite sprite = {
      .name = read.text("name"),
      .sheet = read.number("sheet"),
      .palette_tag = read.number("palette_tag"),
      .shape = read.text("shape"),
      .size = read.number("size"),
      .x = read.number("x"),
      .y = read.number("y"),
      .priority = read.number("priority"),
      .subpriority = read.number("subpriority"),
      .frame = read.number("frame"),
      .flips = {},
      .is_window = read.text("mode") == "window",
      .pixels = {},
      .box = {},
   };
   std::string affine = read.text("affine");
   sprite.flips.is_flipped_h = affine == plan_fields::kPlain && read.is_on("hflip");
   sprite.flips.is_flipped_v = affine == plan_fields::kPlain && read.is_on("vflip");

   int shape = std::max(0, index_of(words.shapes.names(), sprite.shape));
   int size = std::clamp(sprite.size, 0, kMaxSize);
   const auto* found = std::ranges::find_if(sprites::kObjectSizes, [&](const sprites::ObjectSize& known)
                                            { return known.shape == shape && known.size == size; });

   // An engine with more shapes than the GBA has would leave none.
   const sprites::ObjectSize& pixels = found != sprites::kObjectSizes.end() ? *found : sprites::kObjectSizes.front();
   sprite.pixels = {pixels.w, pixels.h};
   sprite.box = affine == "double" ? PlanSize{pixels.w + pixels.w, pixels.h + pixels.h} : sprite.pixels;
   return sprite;
}

int PlanSprite::tiles() const
{
   return pixels.w * pixels.h / Tile::kPixels;
}

ScreenPlan::ScreenPlan(json::Object data, const PlanWords& words) : data_(std::move(data)), words_(&words)
{
}

const json::Object& ScreenPlan::data() const
{
   return data_;
}

const PlanWords& ScreenPlan::words() const
{
   return *words_;
}

std::string ScreenPlan::name() const
{
   return data_.text_or("name", "");
}

std::optional<int> ScreenPlan::given_mode() const
{
   json::Value value = data_.get("mode", 0);
   const int64_t* mode = value.integer();
   return mode != nullptr && *mode >= 0 && *mode < kModes ? std::optional(static_cast<int>(*mode)) : std::nullopt;
}

int ScreenPlan::mode() const
{
   return given_mode().value_or(0);
}

std::vector<PlanLayer> ScreenPlan::layers() const
{
   return items_of(data_, plan_fields::kLayers,
                   [this](const json::Object& item) { return PlanLayer::of(item, mode()); });
}

std::vector<PlanPalette> ScreenPlan::palettes() const
{
   return items_of(data_, plan_fields::kPalettes, PlanPalette::of);
}

std::vector<PlanWindow> ScreenPlan::windows() const
{
   return items_of(data_, plan_fields::kWindows, PlanWindow::of);
}

std::vector<PlanSheet> ScreenPlan::sheets() const
{
   return items_of(data_, plan_fields::kSheets, PlanSheet::of);
}

std::vector<PlanSprite> ScreenPlan::sprites() const
{
   return items_of(data_, plan_fields::kSprites,
                   [this](const json::Object& item) { return PlanSprite::of(item, *words_); });
}

std::optional<std::vector<std::string>> ScreenPlan::steps() const
{
   if (!data_.contains("steps"))
   {
      return words_->default_steps;
   }

   const json::Array* given = data_.array("steps");

   if (given == nullptr || given->texts().size() != given->size())
   {
      return std::nullopt;
   }

   return given->texts();
}

FadeStyle ScreenPlan::fade_style() const
{
   FadeStyle style = words_->handheld;

   if (const json::Object* given = data_.child("fade_style"))
   {
      const bool* alternate = given->get("alternate").flag();
      style.step = static_cast<int>(given->integer("step", style.step));
      style.finish_calls = static_cast<int>(given->integer("finish_calls", style.finish_calls));
      style.is_alternating = alternate != nullptr ? *alternate : style.is_alternating;
      style.rounding = given->text_or("rounding", style.rounding);
   }

   return style;
}

PlanExit ScreenPlan::exit() const
{
   const json::Object* given = data_.child("exit");
   return given == nullptr ? PlanExit{}
                           : PlanExit{given->text_or("call", PlanExit::kClose), given->text_or("next", "")};
}

int ScreenPlan::out_calls() const
{
   std::optional<PlanFade> fade = PlanFade::of(transition(kOut));
   return fade ? static_cast<int>(fade->frames(fade_style()).size()) : 0;
}

json::Value ScreenPlan::transition(const std::string& which) const
{
   json::Value usual = which == kIn ? "from_black" : "to_black";
   const json::Object* given = data_.child("transitions");
   return given != nullptr ? given->get(which, usual) : usual;
}

std::map<int, PlanLayer> ScreenPlan::active_layers(bool later) const
{
   std::map<int, PlanLayer> active;
   std::vector<PlanLayer> all = layers();

   for (bool is_later : {false, true})
   {
      for (const PlanLayer& layer : all)
      {
         if (layer.is_later == is_later && (later || !is_later))
         {
            active.insert_or_assign(layer.bg, layer);
         }
      }
   }

   return active;
}

int64_t ScreenPlan::window_tiles() const
{
   std::vector<PlanWindow> all = windows();
   return std::accumulate(all.begin(), all.end(), int64_t{0},
                          [](int64_t sum, const PlanWindow& window) { return sum + window.tiles(); });
}

std::optional<FadeState> ScreenPlan::fade_at(const std::string& which, int call) const
{
   std::optional<PlanFade> fade = PlanFade::of(transition(which));

   if (!fade)
   {
      return std::nullopt;
   }

   FadeStyle style = fade_style();
   std::vector<PlanFade::Amounts> frames = fade->frames(style);
   auto [background, sprites] = frames[std::min(static_cast<size_t>(std::max(call, 0)), frames.size() - 1)];
   return FadeState{background, sprites, screen_colors::number_of(fade->color), fade->mask, style.rounding};
}

const std::vector<int>& ScreenPlan::layers_of(int mode)
{
   static const LayerTable kLayers = {{{0, 1, 2, 3}, {0, 1, 2}, {2, 3}}};
   return kLayers.at(static_cast<size_t>(mode));
}

bool ScreenPlan::is_affine(int mode, int bg)
{
   static const LayerTable kAffine = {{{}, {2}, {2, 3}}};
   return std::ranges::count(kAffine.at(static_cast<size_t>(mode)), bg) != 0;
}

} // namespace jasper
