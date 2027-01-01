/// @file
/// See import_form.h.
#include "pages/import_form.h"

#include "errors.h"
#include "games/world_import.h"
#include "text.h"

namespace jasper
{

namespace
{

/// @name The kinds in ticks_, and the keys of their lists
///@{
constexpr const char* kMaps = "maps";
constexpr const char* kTilesets = "tilesets";
///@}

/// @name Sizes, in characters and lines
///@{
constexpr float kListWidth = 34;
constexpr float kListHeight = 12;
constexpr float kPreviewHeight = 8;
///@}

constexpr const char* kNothing = "Nothing ticked yet.";

} // namespace

ImportForm::ImportForm(World& target, std::shared_ptr<World> source, const std::string& heading, bool is_ticked) :
   target_(target), source_(std::move(source)), heading_(heading)
{
   for (const std::string& name : source_->map_names())
   {
      ticks_[{kMaps, name}] = is_ticked;
   }

   look_ahead();
}

std::vector<std::string> ImportForm::ticked(const std::vector<std::string>& names, const std::string& kind) const
{
   std::vector<std::string> found;

   for (const std::string& name : names)
   {
      auto tick = ticks_.find({kind, name});

      if (tick != ticks_.end() && tick->second)
      {
         found.push_back(name);
      }
   }

   return found;
}

game_world::Choice ImportForm::choice() const
{
   return {ticked(source_->map_names(), kMaps), ticked(source_->tileset_names(), kTilesets)};
}

std::string ImportForm::refusal() const
{
   return refusal_;
}

void ImportForm::look_ahead()
{
   game_world::Choice chosen = choice();
   preview_.clear();
   refusal_.clear();

   if (chosen.maps.empty() && chosen.tilesets.empty())
   {
      refusal_ = kNothing;
      return;
   }

   try
   {
      preview_ = world_import::describe(world_import::plan(target_, *source_, chosen.maps, chosen.tilesets));
   }
   catch (const StudioError& e)
   {
      refusal_ = message("Can't import: ", e.what());
   }
}

Node ImportForm::list(const std::string& title, const std::vector<std::string>& names, const std::string& kind)
{
   ListNode list;

   for (const std::string& name : names)
   {
      list.entries.push_back({.id = name, .text = name, .ticked = ticks_[{kind, name}]});
   }

   list.tick = [this, kind](const std::string& name, bool ticked)
   {
      ticks_[{kind, name}] = ticked;
      look_ahead();
      refresh();
   };

   return nodes::column({nodes::label(title),
                         Node{std::move(list)}.with({.key = kind, .fills = true, .width = kListWidth,
                                                     .height = kListHeight})}).with({.fills = true});
}

Node ImportForm::view()
{
   TextStyle style = refusal_.empty() || refusal_ == kNothing ? TextStyle::Normal : TextStyle::Error;
   return nodes::column({
      !heading_.empty() ? std::optional(nodes::label(heading_)) : std::nullopt,
      nodes::label("Tick what to import. A map brings the tilesets it draws from, their sheet images and the behaviors "
                   "its cells use."),
      nodes::row({list("Maps", source_->map_names(), kMaps),
                  list("Tilesets", source_->tileset_names(), kTilesets)}).with({.fills = true}),
      nodes::scroll(nodes::label(refusal_.empty() ? join(preview_, "\n") : refusal_, style))
         .with({.height = kPreviewHeight}),
   });
}

} // namespace jasper
