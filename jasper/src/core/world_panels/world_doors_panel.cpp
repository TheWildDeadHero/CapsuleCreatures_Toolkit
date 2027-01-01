/// @file
/// See world_doors_panel.h.
#include "world_panels/world_doors_panel.h"

#include <algorithm>

#include "compilers/movement_rules.h"
#include "errors.h"
#include "text.h"

namespace jasper
{

namespace
{

/// In characters.
constexpr float kBindingsWidth = 56;
constexpr size_t kBasesPerRow = 4;

/// The form's fields.
enum Field : size_t
{
   kTileset,
   kMetatile,
   kDoor,
};

/// The preview's screen and its sprites, in pixels.
namespace screen
{

constexpr int kWidth = 240;
constexpr int kHeight = 160;
constexpr int kCell = 16;
constexpr int kRows = kHeight / kCell;
constexpr int kZoom = 2;
constexpr int kSpriteWidth = 16;
constexpr int kSpriteHeight = 32;
constexpr int kSpritesLeft = 104;
constexpr int kSpriteGap = 8;
constexpr Rgb kGround = {88, 168, 56};
constexpr Rgb kGrid = {104, 184, 72};
constexpr Rgb kOutline = {32, 32, 32};

} // namespace screen

} // namespace

PairOf<WorldDoorsPanel::Actor> WorldDoorsPanel::new_actors()
{
   constexpr Rgb kBlue = {64, 104, 224};
   constexpr Rgb kOrange = {232, 144, 48};
   constexpr int kFrontRow = 6;
   return {{{"A", "blue", kBlue, kFrontRow}, {"B", "orange", kOrange, kFrontRow - 1}}};
}

Node WorldDoorsPanel::view()
{
   Node order = nodes::column({rule_view(), preview_view()});
   return nodes::split(true, {bindings_view().with({.width = kBindingsWidth}),
                              nodes::scroll(order).with({.fills = true})}).with({.fills = true});
}

// -- door bindings ----------------------------------------------------------------------------------------------------

Node WorldDoorsPanel::bindings_view()
{
   TableNode table;
   table.columns = {{"Tileset"}, {"Metatile"}, {"Door"}};

   for (const json::Value& binding : door_edits::bindings(data()))
   {
      std::vector<TableNode::Cell> row;

      for (const char* field : door_edits::kFields)
      {
         row.push_back({binding.object() != nullptr ? binding.object()->text_or(field, "") : ""});
      }

      table.rows.push_back(std::move(row));
   }

   selected_ = selected_ < static_cast<int>(table.rows.size()) ? selected_ : -1;
   table.selected = selected_;
   table.select = [this, rows = table.rows](int row)
   {
      selected_ = row;

      for (size_t i = 0; i < form_.size(); i++)
      {
         form_[i] = rows[static_cast<size_t>(row)][i].text;
      }

      refresh();
   };

   std::vector<std::string> tilesets = world().tileset_names();
   std::vector<std::string> metatiles;

   for (const std::string& name : form_[kTileset] == DoorRule::kAnyTileset ? tilesets : std::vector{form_[kTileset]})
   {
      std::vector<std::string> own = world().metatile_names(name);
      metatiles.insert(metatiles.end(), own.begin(), own.end());
   }

   tilesets.insert(tilesets.begin(), DoorRule::kAnyTileset);
   bool is_chosen = selected_ >= 0;

   return nodes::group("Door bindings by metatile", nodes::column({
      nodes::label("Every cell showing the metatile (on any layer) is the anchor (bottom-left cell) of the door. A "
                   "warp's own door wins on its cell.", TextStyle::Muted),
      Node{std::move(table)}.with({.key = kBindings, .fills = true}),
      nodes::choice("Tileset", tilesets, form_[kTileset], [this](const std::string& name) { fill(kTileset, name); })
         .with({.tip = message(DoorRule::kAnyTileset, ": any of a map's tilesets")}),
      nodes::text_or_pick("Metatile", form_[kMetatile], distinct(metatiles),
                          [this](const std::string& text) { fill(kMetatile, text); }),
      nodes::text_or_pick("Door", form_[kDoor], door_edits::door_keys(world()),
                          [this](const std::string& text) { fill(kDoor, text); }).with({.tip = "door:NAME"}),
      nodes::row({
         nodes::button("Add", [this] { add(); }).with({.tip = "Bind the door to every cell showing the metatile"}),
         nodes::button("Apply", [this] { apply(); })
            .with({.tip = "Change the chosen binding to the form's", .enabled = is_chosen}),
         nodes::button("Remove", [this] { remove(); }).with({.enabled = is_chosen}),
      }),
   }).with({.fills = true})).with({.fills = true});
}

void WorldDoorsPanel::fill(size_t field, const std::string& text)
{
   form_[field] = trimmed(text);
   refresh();
}

void WorldDoorsPanel::add()
{
   if (change("Add door binding", [&](json::Object& data) { door_edits::add(data, form_); }))
   {
      selected_ = static_cast<int>(door_edits::bindings(data()).size()) - 1;
      refresh();
   }
}

void WorldDoorsPanel::apply()
{
   change("Door binding", [&](json::Object& data) { door_edits::set(data, selected_, form_); });
}

void WorldDoorsPanel::remove()
{
   change("Remove door binding", [&](json::Object& data) { door_edits::remove(data, selected_); });
}

// -- draw order -------------------------------------------------------------------------------------------------------

void WorldDoorsPanel::set(const std::string& field, int64_t value)
{
   if (value != draw_order_edits::number(data(), field))
   {
      change("Draw order", [&](json::Object& data) { draw_order_edits::set(data, field, value); });
   }
}

Node WorldDoorsPanel::rule_view()
{
   bool is_set = draw_order_edits::is_set(data());
   std::vector<Node> items = {nodes::label(is_set ? "The world states its rule."
                                                  : "The world states no rule: the engine's default (lower on screen "
                                                    "in front).", TextStyle::Muted)};

   for (const draw_order_edits::Number& number : draw_order_edits::kNumbers)
   {
      items.push_back(nodes::number(number.field, draw_order_edits::number(data(), number.field), number.least,
                                    number.most, [this, field = number.field](int64_t value) { set(field, value); })
                         .with({.tip = number.tip}));
   }

   std::vector<std::string> powers;

   for (int power = 1; power <= DrawOrder::kMaxWrap; power += power)
   {
      powers.push_back(std::to_string(power));
   }

   for (const char* field : draw_order_edits::kPowers)
   {
      items.push_back(nodes::choice(field, powers, std::to_string(draw_order_edits::number(data(), field)),
                                    [this, field](const std::string& power) { set(field, std::stoi(power)); })
                         .with({.tip = message("A power of two up to ", DrawOrder::kMaxWrap)}));
   }

   items.push_back(nodes::label("Base per elevation (added first; higher draws behind)"));
   std::vector<int64_t> bases = draw_order_edits::bases(data());

   for (size_t first = 0; first < bases.size(); first += kBasesPerRow)
   {
      std::vector<Node> numbers;

      for (size_t level = first; level < std::min(first + kBasesPerRow, bases.size()); level++)
      {
         auto set_base = [this, level = static_cast<int>(level)](int64_t value)
         {
            change("Draw order", [&](json::Object& data) { draw_order_edits::set_base(data, level, value); });
         };

         numbers.push_back(nodes::number(to_text(level), bases[level], 0, DrawOrder::kMaxByte, set_base)
                              .with({.key = message("base ", level)}));
      }

      items.push_back(nodes::row(std::move(numbers)));
   }

   items.push_back(nodes::button("Reset to the default rule", [this]
   {
      change("Draw order", [](json::Object& data) { data.remove(draw_order_edits::kKey); });
   }).with({.tip = "Remove the world's rule: lower on screen in front", .enabled = is_set}));

   return nodes::group("Object draw order", nodes::column(std::move(items)));
}

Node WorldDoorsPanel::preview_view()
{
   std::vector<Node> items;

   for (Actor& actor : actors_)
   {
      auto set_number = [this](int& number)
      {
         return [this, &number](int64_t value)
         {
            number = static_cast<int>(value);
            refresh();
         };
      };

      items.push_back(nodes::row({
         nodes::label(message(actor.name, " (", actor.color_name, ")")),
         nodes::number("Row", actor.row, 0, screen::kRows - 1, set_number(actor.row))
            .with({.key = "row " + actor.name}),
         nodes::number("Elevation", actor.elevation, 0, Elevation::kCount - 1, set_number(actor.elevation))
            .with({.key = "elevation " + actor.name}),
      }));
   }

   items.push_back(result_view());
   return nodes::group("Preview: two objects", nodes::column(std::move(items)));
}

Node WorldDoorsPanel::result_view() const
{
   std::vector<draw_order_edits::Sprite> sprites;

   for (const Actor& actor : actors_)
   {
      sprites.push_back({actor.name, (actor.row + 1) * screen::kCell, actor.elevation});
   }

   try
   {
      std::vector<draw_order_edits::Sprite> ordered = draw_order_edits::order(data(), std::move(sprites));
      const draw_order_edits::Sprite& front = ordered.front();
      const draw_order_edits::Sprite& back = ordered.back();

      return nodes::column({
         Node{PictureNode{.image = std::make_shared<PixelImage>(draw(ordered)), .zoom = screen::kZoom}}
            .with({.key = kPreview}),
         nodes::label(message(front.name, " is in front: sort key ", front.key(), " (priority ", front.priority,
                              ", sub-priority ", front.sub_priority, ") against ", back.key(), " of ", back.name,
                              " (priority ", back.priority, ", sub-priority ", back.sub_priority,
                              "); lower draws in front, a tie goes to the lower edge.")),
      });
   }
   catch (const StudioError& e)
   {
      return nodes::label(e.what(), TextStyle::Error);
   }
}

PixelImage WorldDoorsPanel::draw(const std::vector<draw_order_edits::Sprite>& ordered) const
{
   PixelImage image = PixelImage::blank(screen::kWidth, screen::kHeight);

   for (int y = 0; y < image.h; y++)
   {
      for (int x = 0; x < image.w; x++)
      {
         image.set(static_cast<size_t>(y * image.w + x), y % screen::kCell == 0 ? screen::kGrid : screen::kGround);
      }
   }

   for (auto sprite = ordered.rbegin(); sprite != ordered.rend(); ++sprite)
   {
      auto actor = std::ranges::find(actors_, sprite->name, &Actor::name);
      int left = screen::kSpritesLeft + static_cast<int>(actor - actors_.begin()) * screen::kSpriteGap;
      int right = left + screen::kSpriteWidth;
      int top = sprite->bottom - screen::kSpriteHeight;

      for (int y = std::max(top, 0); y < std::min(sprite->bottom, image.h); y++)
      {
         for (int x = left; x < right; x++)
         {
            bool is_edge = x == left || x == right - 1 || y == top || y == sprite->bottom - 1;
            image.set(static_cast<size_t>(y * image.w + x), is_edge ? screen::kOutline : actor->color);
         }
      }
   }

   return image;
}

} // namespace jasper
