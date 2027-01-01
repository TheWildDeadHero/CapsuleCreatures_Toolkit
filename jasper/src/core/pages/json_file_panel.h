/// @file
/// Shows any JSON file as a tree, to look at. It has a window of its own.
#pragma once

#include <set>

#include "games/json_file.h"
#include "panels/panel.h"

namespace jasper
{

class JsonFilePanel : public Panel
{
public:
   static constexpr const char* kTitle = "Data view (read-only)";
   static constexpr const char* kValues = "values";

   explicit JsonFilePanel(JsonFile file);

   Node view() override;

private:
   /// What is inside a value, with what was opened below it.
   /// @param place  the numbers of the entries down to the value
   std::vector<ListEntry> entries(const JsonPart& value, const std::string& place) const;
   void toggle(const std::string& place);
   void choose_file();

   JsonFile file_;
   std::set<std::string> opened_;
};

} // namespace jasper
