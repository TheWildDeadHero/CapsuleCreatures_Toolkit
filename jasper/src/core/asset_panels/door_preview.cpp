/// @file
/// See door_preview.h.
#include "asset_panels/door_preview.h"

#include <algorithm>
#include <limits>

#include "assets/doors/door_picture.h"
#include "assets/doors/door_sounds.h"
#include "assets/sprites/sprite_steps.h"
#include "compilers/assets/door_compiler.h"
#include "compilers/event_compiler.h"
#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr int kZoom = 4;
constexpr const char* kAlone = "(the door alone)";

/// A world for the choice: its folder and its name.
std::string name_of(const std::filesystem::path& path)
{
   return message(path.parent_path().filename().string(), "/", path.filename().string());
}

} // namespace

DoorPreview::DoorPreview(AssetSession& session) : session_(session)
{
}

void DoorPreview::show(const std::string& key, std::shared_ptr<const CompiledDoor> door)
{
   key_ = key;
   door_ = std::move(door);

   if (door_ != nullptr && (is_last_frame_ || (frame_ && *frame_ >= door_->frames)))
   {
      frame_ = door_->frames > 0 ? Frame(door_->frames - 1) : std::nullopt;
   }

   if (!key_.empty())
   {
      offer_worlds();
      locate();
   }
}

void DoorPreview::forget_frame()
{
   stop_playing();
   is_last_frame_ = true;
}

// -- the steps --------------------------------------------------------------------------------------------------------

void DoorPreview::play(const std::vector<json::Value>& frames)
{
   stop_playing();
   std::ranges::transform(frames, std::back_inserter(timeline_), [](const json::Value& frame)
   {
      std::optional<int64_t> number = frame.whole();
      return number ? Frame(static_cast<size_t>(*number)) : std::nullopt;
   });

   if (!timeline_.empty())
   {
      started_ = std::chrono::steady_clock::now();
      wait();
   }

   refresh();
}

void DoorPreview::wait()
{
   constexpr double kTick = 0.016;
   timer_ = later(kTick, [this] { tick(); });
}

void DoorPreview::tick()
{
   using std::chrono::milliseconds;
   auto passed = std::chrono::duration_cast<milliseconds>(std::chrono::steady_clock::now() - started_);
   auto at = static_cast<size_t>(sprite_steps::ms_to_frames(passed.count()));
   size_t before = std::exchange(played_, std::min(at, timeline_.size() - 1));

   if (at < timeline_.size())
   {
      wait();
   }
   else
   {
      // The last step stays.
      timer_.reset();
   }

   if (timeline_[before] == timeline_[played_])
   {
      return;
   }

   if (part_->show)
   {
      part_->show(picture());
   }
   else
   {
      refresh();
   }
}

void DoorPreview::stop_playing()
{
   if (timer_ != nullptr)
   {
      timer_->cancel();
      timer_.reset();
   }

   timeline_.clear();
   played_ = 0;
}

void DoorPreview::stop()
{
   stop_playing();
   world_.reset();
   world_path_.clear();
}

// -- the view ---------------------------------------------------------------------------------------------------------

Node DoorPreview::view()
{
   if (key_.empty())
   {
      return nodes::label("");
   }

   std::vector<std::string> names = {kAlone};
   std::ranges::transform(worlds_, std::back_inserter(names), name_of);
   auto shown = std::ranges::find(worlds_, world_path_);
   bool has_world = world_ != nullptr && shown != worlds_.end();
   std::optional<Node> map;
   std::optional<Node> cell;

   if (has_world)
   {
      map = nodes::choice("Map", world_->map_names(), map_, [this](const std::string& name)
      {
         map_ = name;
         find_cell(true);
      });
      cell = nodes::row({
         place("Anchor cell x", &Cell::x),
         place("y", &Cell::y),
         nodes::button("Bound cell", [this] { find_cell(false); })
            .with({.tip = "The map's first cell bound to this door (a warp's door, or a bound metatile)"}),
      });
   }

   return nodes::column({
      nodes::row({
         nodes::choice_at("World", std::move(names), has_world ? static_cast<int>(shown - worlds_.begin()) + 1 : 0,
                          [this](int place)
         {
            pick_world(place == 0 ? std::filesystem::path() : worlds_.at(static_cast<size_t>(place) - 1));
         }).with({.fills = true}),
         nodes::button("Browse...", [this]
         {
            open_file({"Preview on a world", {"json"}},
                      [this](const std::filesystem::path& path) { pick_world(real_path(path)); });
         }).with({.key = "browse", .tip = "Preview on another world's map"}),
      }),
      map,
      cell,
      door_ != nullptr ? std::optional(frame_choice()) : std::nullopt,
      door_ != nullptr ? std::optional(nodes::live(part_, picture()).with({.fills = true})) : std::nullopt,
      nodes::label(where_, TextStyle::Muted).with({.key = kWhere}),
   }).with({.fills = true});
}

Node DoorPreview::frame_choice()
{
   std::vector<std::string> names = {doors::kClosedWord};

   for (size_t i = 0; i < door_->frames; i++)
   {
      names.push_back(std::to_string(i));
   }

   return nodes::choice_at("Frame", std::move(names), frame_ ? static_cast<int>(*frame_) + 1 : 0, [this](int place)
   {
      stop_playing();
      frame_ = place == 0 ? std::nullopt : Frame(static_cast<size_t>(place) - 1);
      is_last_frame_ = false;
      refresh();
   });
}

Node DoorPreview::picture() const
{
   Frame shown = timeline_.empty() ? frame_ : timeline_.at(played_);
   std::optional<PixelImage> image;

   if (shown && *shown >= door_->frames)
   {
      shown = door_->frames > 0 ? Frame(door_->frames - 1) : std::nullopt;
   }

   if (world_ != nullptr && !map_.empty())
   {
      image = door_picture::on_map(*world_, map_, anchor_, *door_, shown);
   }

   return nodes::scroll(nodes::picture(image ? *std::move(image) : door_picture::alone(*door_, shown), kZoom)
                           .with({.key = kPicture})).with({.fills = true});
}

Node DoorPreview::place(const std::string& label, int Cell::*axis)
{
   return nodes::number(label, anchor_.*axis, event_format::kLeastCell, event_format::kMostCell,
                        [this, axis](int64_t number)
   {
      anchor_.*axis = static_cast<int>(number);
      refresh();
   });
}

// -- the place --------------------------------------------------------------------------------------------------------

void DoorPreview::offer_worlds()
{
   worlds_ = DoorSounds::worlds_near(session_.manifest().path());

   if (!picked_.empty() && std::ranges::find(worlds_, picked_) == worlds_.end())
   {
      worlds_.push_back(picked_);
   }

   open_world(is_alone_ ? std::filesystem::path() : !picked_.empty() ? picked_
                                                 : !worlds_.empty()  ? worlds_.front()
                                                                     : std::filesystem::path());
}

void DoorPreview::open_world(const std::filesystem::path& path)
{
   if (path == world_path_)
   {
      return;
   }

   world_.reset();
   world_path_ = path;
   std::vector<std::string> maps;

   try
   {
      if (!path.empty())
      {
         world_ = std::make_unique<World>(path);
         maps = world_->map_names();
      }
   }
   catch (const StudioError& e)
   {
      where_ = message("cannot open ", path.string(), ": ", e.what());
   }

   map_ = contains(maps, map_) ? map_ : maps.empty() ? "" : maps.front();
}

void DoorPreview::locate()
{
   std::string wanted = message(key_, "\n", world_path_.string());

   if (world_ == nullptr || located_ == wanted)
   {
      return;
   }

   located_ = wanted;
   auto found = door_edits::find(*world_, key_, map_);

   if (!found)
   {
      where_ = message("No map of this world binds ", key_, " (World > Doors and draw order, or the door of a warp): "
                       "pick a map and a cell");
      return;
   }

   map_ = found->first;
   anchor_ = found->second.cell;
   where_ = text_of(found->second);
}

std::string DoorPreview::text_of(const door_edits::DoorCell& cell) const
{
   return message(map_, " ", cell.cell.x, ",", cell.cell.y, ": ", cell.source);
}

void DoorPreview::pick_world(const std::filesystem::path& path)
{
   picked_ = path;
   is_alone_ = path.empty();
   where_.clear();
   offer_worlds();
   locate();
   refresh();
}

void DoorPreview::find_cell(bool is_quiet)
{
   if (world_ != nullptr && !map_.empty())
   {
      attempt("Bound cell", [&]
      {
         std::vector<door_edits::DoorCell> cells = door_edits::cells(*world_, map_, key_);

         if (!cells.empty())
         {
            anchor_ = cells.front().cell;
            where_ = text_of(cells.front());
         }
         else if (!is_quiet)
         {
            say(message("No cell of ", map_, " is bound to ", key_));
         }
      });
   }

   refresh();
}

} // namespace jasper
