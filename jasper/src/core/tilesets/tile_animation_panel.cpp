/// @file
/// See tile_animation_panel.h.
#include "tilesets/tile_animation_panel.h"

#include <algorithm>
#include <charconv>

#include "compilers/tileset_rules.h"
#include "errors.h"
#include "text.h"
#include "tilesets/fixed_tileset_edits.h"
#include "tilesets/tileset_edits.h"
#include "tilesets/tileset_panel.h"

namespace jasper
{

namespace
{

/// Widths in characters and heights in lines.
constexpr float kListWidth = 24;
constexpr float kListHeight = 6;
constexpr float kTargetsHeight = 6;
constexpr float kNumberWidth = 9;
constexpr int kPreviewZoom = 2;

/// What a phase the compiler chooses shows.
constexpr const char* kAuto = "auto";

/// The GBA's screen frames per second: its clock over the cycles of a frame.
constexpr double kFramesPerSecond = 16'777'216.0 / 280'896.0;

/// Screen frames between two pictures of the preview.
constexpr double kFramesPerStep = 2;

/// Columns of the targets' table.
enum Column
{
   kFirstTile,
   kOffset,
   kPhase,
};

/// A whole number that is not negative, or nothing.
std::optional<int64_t> number_in(const std::string& text)
{
   int64_t number = 0;
   const char* end = text.data() + text.size();
   auto [rest, problem] = std::from_chars(text.data(), end, number);
   return problem == std::errc() && rest == end && number >= 0 ? std::optional(number) : std::nullopt;
}

/// A text or a number as a field shows it.
std::string shown(const json::Value& value)
{
   if (const std::string* text = value.text())
   {
      return *text;
   }

   const int64_t* number = value.integer();
   return number != nullptr ? std::to_string(*number) : "";
}

} // namespace

TileAnimationPanel::TileAnimationPanel(TilesetPanel& owner) : owner_(owner)
{
}

std::vector<const json::Object*> TileAnimationPanel::animations() const
{
   const json::Object* data = owner_.tileset();
   return data != nullptr ? tile_animations::all(*data) : std::vector<const json::Object*>();
}

const TileAnimation* TileAnimationPanel::compiled() const
{
   if (owner_.pictures() == nullptr)
   {
      return nullptr;
   }

   const std::vector<TileAnimation>& all = owner_.pictures()->tileset().animations;
   return chosen_ < static_cast<int>(all.size()) ? &all[static_cast<size_t>(chosen_)] : nullptr;
}

// -- playing ----------------------------------------------------------------------------------------------------------

int TileAnimationPanel::time() const
{
   if (!started_)
   {
      return 0;
   }

   return static_cast<int>(std::chrono::duration<double>(Clock::now() - *started_).count() * kFramesPerSecond);
}

void TileAnimationPanel::play()
{
   started_ = Clock::now();
   step();
}

void TileAnimationPanel::step()
{
   waiting_ = later(kFramesPerStep / kFramesPerSecond, [this] { step(); });
   refresh();
}

void TileAnimationPanel::stop()
{
   if (waiting_ != nullptr)
   {
      waiting_->cancel();
   }

   waiting_.reset();
   started_.reset();
}

// -- changing ---------------------------------------------------------------------------------------------------------

void TileAnimationPanel::change(const std::string& label, const std::function<void(json::Object&, int)>& work)
{
   owner_.change_tileset(label, [&](Document& document) { work(document.edit_data(), chosen_); });
}

void TileAnimationPanel::add()
{
   change("Add animation", [this](json::Object& data, int)
   {
      std::vector<std::string> sheets = tileset_edits::names(data, "sheets");

      if (sheets.empty())
      {
         throw DocumentError("the tileset needs a sheet first (its frames are another sheet's tiles)");
      }

      std::vector<std::string> names = tileset_edits::names(data, "animations");
      tile_animations::add(data, tileset_edits::unique_name(names, "animation"), sheets.back(), sheets.front() + ":0");
      chosen_ = static_cast<int>(names.size());
      picked_target_ = -1;
   });
}

void TileAnimationPanel::remove()
{
   change("Remove animation", tile_animations::remove);
   picked_target_ = -1;
}

void TileAnimationPanel::set(const std::string& key, const json::Value& value)
{
   change("Animation", [&](json::Object& data, int index) { tile_animations::set(data, index, {{key, value}}); });
}

void TileAnimationPanel::set_period(int64_t period, const json::Value& phase)
{
   tile_animations::Fields fields = {{"period", period}};

   if (const int64_t* frames = phase.integer())
   {
      fields.emplace_back("phase", std::min(*frames, period - 1));
   }

   change("Animation", [&](json::Object& data, int index) { tile_animations::set(data, index, fields); });
}

void TileAnimationPanel::set_first(const std::string& text, const std::string& key)
{
   std::string typed = trimmed(text);

   if (key != "at")
   {
      if (!typed.empty())
      {
         set(key, typed);
      }
   }
   else if (std::optional<int64_t> tile = number_in(typed))
   {
      set(key, *tile);
   }
   else
   {
      say("The first tile is a number, counted from the placement's first tile");
      refresh();
   }
}

void TileAnimationPanel::set_phase(const std::string& text, int64_t period)
{
   std::string typed = trimmed(text);

   if (typed.empty() || typed == kAuto)
   {
      set("phase", nullptr);
   }
   else if (std::optional<int64_t> phase = number_in(typed))
   {
      set("phase", std::min(*phase, period - 1));
   }
   else
   {
      say("The phase is a number of frames, or auto");
      refresh();
   }
}

void TileAnimationPanel::change_target(int row, int column, const std::string& text, const std::string& key)
{
   std::vector<const json::Object*> all = animations();
   std::vector<json::Object> targets;

   for (const json::Object* target : tile_animations::targets_of(*all.at(static_cast<size_t>(chosen_))))
   {
      targets.push_back(*target);
   }

   std::string typed = trimmed(text);
   std::optional<int64_t> number = number_in(typed);
   bool names_sheet = column == kFirstTile && key == "tiles";
   bool takes_text = names_sheet ? !typed.empty() : column == kPhase && typed.empty();

   if (!takes_text && (names_sheet || !number))
   {
      say("A target's first tile is a tile reference, its offset and phase numbers");
      refresh();
      return;
   }

   std::string field = column == kFirstTile ? key : column == kOffset ? "offset" : "phase";
   json::Value value = names_sheet ? json::Value(typed) : number ? json::Value(*number) : json::Value();
   targets.at(static_cast<size_t>(row)).set(field, value);
   change("Animation target",
          [&](json::Object& data, int index) { tile_animations::set_targets(data, index, targets); });
}

void TileAnimationPanel::remove_target()
{
   change("Remove target", [this](json::Object& data, int index)
   {
      tile_animations::remove_target(data, index, picked_target_);
   });
   picked_target_ = -1;
   refresh();
}

void TileAnimationPanel::use_targets(bool is_on)
{
   change("Animation targets", is_on ? tile_animations::use_targets : tile_animations::drop_targets);
}

// -- what it shows ----------------------------------------------------------------------------------------------------

Node TileAnimationPanel::view()
{
   std::vector<const json::Object*> all = animations();
   chosen_ = std::max(0, std::min(chosen_, static_cast<int>(all.size()) - 1));
   ListNode list;

   for (size_t i = 0; i < all.size(); i++)
   {
      ListEntry entry;
      entry.id = std::to_string(i);
      entry.text = all[i]->text_or("name", message("animation ", i));
      list.entries.push_back(std::move(entry));
   }

   list.selected = all.empty() ? "" : std::to_string(chosen_);
   list.select = [this](const std::string& id)
   {
      chosen_ = static_cast<int>(number_in(id).value_or(0));
      picked_target_ = -1;
      refresh();
   };

   Node detail = nodes::label("The tileset has no animations: water and flowers that move are made here.",
                              TextStyle::Muted);

   if (!all.empty())
   {
      detail = form(*all[static_cast<size_t>(chosen_)]).with({.key = std::to_string(chosen_)});
   }

   return nodes::row({
      nodes::column({
         Node{std::move(list)}.with({.key = kList, .height = kListHeight}),
         nodes::row({
            nodes::button("Add", [this] { add(); }).with({.enabled = owner_.tileset() != nullptr}),
            nodes::button("Remove", [this] { remove(); }).with({.enabled = !all.empty()}),
         }),
      }).with({.width = kListWidth}),
      detail.with({.fills = true}),
   });
}

Node TileAnimationPanel::form(const json::Object& animation)
{
   std::string key(tile_animations::tile_key(*owner_.tileset()));
   bool has_targets = !tile_animations::targets_of(animation).empty();
   int64_t period = animation.integer("period", tileset_compiler::kDefaultAnimationPeriod);
   std::string phase = shown(animation.get("phase"));
   std::vector<std::string> words;

   for (const tileset_compiler::ShiftRule& rule : tileset_compiler::kOnShift)
   {
      words.emplace_back(rule.word);
   }

   return nodes::column({
      nodes::text("Name", animation.text_or("name", ""),
                  [this](const std::string& text) { set("name", trimmed(text)); }),
      nodes::text("First tile", shown(animation.get(key)),
                  [this, key](const std::string& text) { set_first(text, key); })
         .with({.tip = "First replaced tile: \"sheet:index\", or for a fixed tileset its number counted from the "
                       "placement's first tile", .enabled = !has_targets}),
      nodes::number("Tiles", animation.integer("count", 1), 1, tileset_compiler::kMaxAnimationTiles,
                    [this](int64_t count) { set("count", count); }),
      nodes::choice("Frame sheet", owner_.sheet_names(), animation.text_or("frames", ""),
                    [this](const std::string& name) { set("frames", name); }),
      nodes::number("Period", period, 1, tileset_compiler::kMaxAnimationPeriod,
                    [this, phase = animation.get("phase")](int64_t frames) { set_period(frames, phase); })
         .with({.tip = "Screen frames each frame is shown"}),
      nodes::text("Phase", phase.empty() ? kAuto : phase,
                  [this, period](const std::string& text) { set_phase(text, period); })
         .with({.tip = "Frames into the period when a map is entered (auto: the compiler spreads the map's animations "
                       "over their periods)", .enabled = !has_targets}),
      nodes::check("Start from the sheet's own tiles", animation.get("from_sheet") == json::Value(true),
                   [this](bool is_on) { set("from_sheet", is_on); })
         .with({.tip = "No frame is uploaded when a map is entered: the tileset's own tiles show until the first frame "
                       "change"}),
      nodes::choice("On a map shift", words, animation.text_or("on_shift", words.front()),
                    [this](const std::string& word) { set("on_shift", word); })
         .with({.tip = "When the walker steps onto a connected map that runs it too: keep (runs on), reload (its tiles "
                       "are reloaded) or restart (reloaded and started over)"}),
      targets_view(animation, key),
      preview(animation),
   });
}

Node TileAnimationPanel::targets_view(const json::Object& animation, const std::string& key)
{
   std::vector<const json::Object*> targets = tile_animations::targets_of(animation);
   TableNode table;
   table.columns = {{.title = "First tile", .is_text = true},
                    {.title = "Offset", .is_text = true, .width = kNumberWidth},
                    {.title = "Phase", .is_text = true, .width = kNumberWidth}};

   for (const json::Object* target : targets)
   {
      table.rows.push_back({{shown(target->get(key))}, {std::to_string(target->integer("offset", 0))},
                            {shown(target->get("phase"))}});
   }

   table.selected = picked_target_;
   table.select = [this](int row)
   {
      picked_target_ = row;
      refresh();
   };
   table.commit = [this, key](int row, int column, const std::string& text) { change_target(row, column, text, key); };

   std::optional<Node> shown_table;

   if (!targets.empty())
   {
      shown_table = Node{std::move(table)}.with(
         {.key = kTargets, .tip = "First tile: \"sheet:index\" (a fixed tileset: a tile of its placement); offset: the "
                                  "frame it shows while target 0 shows frame 0; phase: frames into the period at map "
                                  "entry (empty: the animation's)", .height = kTargetsHeight});
   }

   return nodes::column({
      nodes::check("Several targets (the frames stored once)", !targets.empty(),
                   [this](bool is_on) { use_targets(is_on); }),
      shown_table,
      nodes::row({
         nodes::button("Add target", [this]
         {
            change("Add target", [](json::Object& data, int index)
            {
               const json::Object& current = *tile_animations::all(data).at(static_cast<size_t>(index));
               tile_animations::add_target(data, index, tile_animations::next_range(data, current));
            });
         }).with({.tip = "Another tile range showing the same frames"}),
         nodes::button("Remove target", [this] { remove_target(); }).with({.enabled = picked_target_ >= 0}),
      }),
   });
}

Node TileAnimationPanel::preview(const json::Object& animation)
{
   const TilesetPictures* pictures = owner_.pictures();
   const TileAnimation* made = compiled();

   if (made == nullptr)
   {
      return nodes::label("The tileset does not compile", TextStyle::Muted);
   }

   const json::Object& data = *owner_.tileset();
   std::vector<const json::Object*> targets = tile_animations::targets_of(animation);
   int64_t first = (targets.empty() ? animation : *targets.front()).integer("at", 0);
   std::optional<int> bank = fixed_tileset::place_of(data) != nullptr ? fixed_tileset::bank_of_tile(data, first)
                                                                      : std::nullopt;
   int now = time();
   size_t count = made->frames.size();
   std::string frames;

   for (int frame : TilesetPictures::frames_at(*made, now))
   {
      frames += message(" ", frame);
   }

   std::shared_ptr<const PixelImage> image = pictures->targets(*made, animation.text_or("frames", ""), bank, now);
   std::optional<Node> picture;

   if (image != nullptr)
   {
      picture = Node{PictureNode{.image = image, .zoom = kPreviewZoom}}.with({.key = kPreview});
   }

   return nodes::column({
      nodes::label(message(count, " frames, offsets 0-", count - 1, "; the targets of the tileset save ",
                           pictures->saved_by_targets(), " bytes of ROM"), TextStyle::Muted),
      picture,
      nodes::row({
         nodes::button(started_ ? "Pause" : "Play", [this]
         {
            if (started_)
            {
               stop();
               refresh();
            }
            else
            {
               play();
            }
         }),
         nodes::label(message("display frame ", now, ": frames", frames), TextStyle::Muted).with({.fills = true}),
      }),
   });
}

} // namespace jasper
