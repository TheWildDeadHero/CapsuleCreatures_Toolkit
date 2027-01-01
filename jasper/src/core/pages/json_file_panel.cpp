/// @file
/// See json_file_panel.h.
#include "pages/json_file_panel.h"

#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kOpen = "Open data file";
constexpr const char* kClosedMark = "\u25b8 ";
constexpr const char* kOpenedMark = "\u25be ";

} // namespace

JsonFilePanel::JsonFilePanel(JsonFile file) : file_(std::move(file))
{
}

Node JsonFilePanel::view()
{
   ListNode tree = {.entries = entries(JsonPart(file_.data), ""), .selected = "",
                    .select = [this](const std::string& place) { toggle(place); }, .activate = {}, .tick = {}};
   return nodes::column({
      nodes::row({nodes::label(file_.banner()).with({.fills = true}),
                  nodes::button("Open\u2026", [this] { choose_file(); })}),
      Node{std::move(tree)}.with({.key = kValues, .fills = true}),
   }).with({.fills = true});
}

std::vector<ListEntry> JsonFilePanel::entries(const JsonPart& value, const std::string& place) const
{
   std::vector<ListEntry> shown;
   auto parts = value.inside();

   for (size_t i = 0; i < parts.size(); i++)
   {
      const auto& [name, part] = parts[i];
      std::string here = message(place, "/", i);
      bool is_open = opened_.contains(here);
      ListEntry entry = {.id = here, .text = part.opens() ? (is_open ? kOpenedMark : kClosedMark) + name : name,
                         .detail = part.summary()};

      if (is_open)
      {
         entry.entries = entries(part, here);
      }

      shown.push_back(std::move(entry));
   }

   return shown;
}

void JsonFilePanel::toggle(const std::string& place)
{
   if (opened_.erase(place) == 0)
   {
      opened_.insert(place);
   }

   refresh();
}

void JsonFilePanel::choose_file()
{
   open_file({.title = "Open data file (read-only)", .extensions = {"json"}}, [this](const std::filesystem::path& path)
   {
      attempt(kOpen, [&]
      {
         file_ = JsonFile::open(path);
         opened_.clear();
      });
   });
}

} // namespace jasper
