/// @file
/// See map_panel.h.
#include "world_panels/map_panel.h"

#include "errors.h"
#include "text.h"

namespace jasper
{

const std::string& MapPanel::map_name() const
{
   return map_name_;
}

Document* MapPanel::map() const
{
   if (map_name_.empty())
   {
      return nullptr;
   }

   try
   {
      return &world().map(map_name_);
   }
   catch (const StudioError&)
   {
      return nullptr;
   }
}

void MapPanel::appear(const std::optional<std::string>& map)
{
   map_in_front_ = map.value_or("");

   if (does_follow_ && map)
   {
      map_name_ = *map;
   }
}

void MapPanel::settle_map()
{
   std::vector<std::string> names = world().map_names();

   if (!contains(names, map_name_))
   {
      map_name_ = names.empty() ? "" : names.front();
   }
}

void MapPanel::show_map(const std::string& name)
{
   does_follow_ = name == map_in_front_;
   map_name_ = name;
   refresh();
}

Node MapPanel::map_choice()
{
   return nodes::choice("Map", world().map_names(), map_name_, [this](const std::string& name) { show_map(name); });
}

Node MapPanel::follow_check()
{
   return nodes::check("Follow the Map tab", does_follow_, [this](bool is_on)
   {
      does_follow_ = is_on;
      appear(map_in_front_.empty() ? std::nullopt : std::optional(map_in_front_));
      refresh();
   });
}

bool MapPanel::change_map(const std::string& label, const Change& work)
{
   Document* shown = map();
   return shown != nullptr && change(label, *shown, work);
}

Node MapPanel::problem_list(const std::vector<std::string>& found, const std::string& none)
{
   std::vector<Node> lines;

   for (const std::string& line : found)
   {
      lines.push_back(nodes::label(line, line.starts_with("error")     ? TextStyle::Error
                                         : line.starts_with("warning") ? TextStyle::Warning
                                                                       : TextStyle::Muted));
   }

   if (lines.empty())
   {
      lines.push_back(nodes::label(none, TextStyle::Muted));
   }

   return nodes::column(std::move(lines));
}

} // namespace jasper
