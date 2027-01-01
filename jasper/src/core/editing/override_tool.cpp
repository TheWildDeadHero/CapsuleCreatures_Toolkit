/// @file
/// See override_tool.h.
#include "editing/override_tool.h"

#include "editing/map_session.h"
#include "text.h"
#include "world_edits/override_edits.h"

namespace jasper
{

namespace
{

constexpr const char* kPaint = "Paint the chosen set's cells";
constexpr const char* kErase = "Take cells out of the set";

/// @name How marks look
///@{
constexpr Rgb kChosenColor = {230, 60, 200};
constexpr Rgb kOtherColor = {150, 90, 220};
constexpr float kChosenOpacity = 0.55f;
constexpr float kOtherOpacity = 0.35f;
constexpr const char* kLetter = "O";
///@}

} // namespace

std::optional<std::string> OverrideSelection::of(const std::string& name, const json::Object& data) const
{
   return map == name && contains(override_edits::names(data), set) ? std::optional(set) : std::nullopt;
}

OverrideTool::OverrideTool(OverrideSelection& selection) : selection_(selection)
{
}

std::string OverrideTool::id() const
{
   return kId;
}

std::string OverrideTool::title() const
{
   return "Override sets";
}

std::string OverrideTool::tip() const
{
   return "Drag over cells, with Shift for a rectangle: they join the override set chosen on the Override sets tab, "
          "showing its metatile on its layer when a script applies the set (or are taken out of the set)";
}

bool OverrideTool::takes_drags() const
{
   return true;
}

Node OverrideTool::settings(std::function<void()> changed)
{
   return nodes::choice("Drag", {kPaint, kErase}, does_erase_ ? kErase : kPaint,
                        [this, changed](const std::string& picked)
   {
      does_erase_ = picked == kErase;
      changed();
   });
}

void OverrideTool::apply(const std::vector<Cell>& cells, MapSession& session)
{
   std::optional<std::string> set = session.map() != nullptr ? selection_.of(*session.map_name(), *session.map())
                                                             : std::nullopt;

   if (!set)
   {
      session.say("Choose an override set of this map first (Override sets tab)");
   }
   else if (does_erase_)
   {
      session.edit_map("Erase override cells",
                       [&](json::Object& map) { override_edits::erase(map, *set, cells, selection_.layer); });
   }
   else
   {
      session.edit_map("Paint override cells", [&](json::Object& map)
      {
         override_edits::paint(map, *set, cells, selection_.layer, selection_.metatile);
      });
   }
}

MapMarks OverrideTool::marks(const MapSession& session) const
{
   MapMarks marks;

   if (session.map() == nullptr)
   {
      return marks;
   }

   std::optional<std::string> chosen = selection_.of(*session.map_name(), *session.map());

   for (const json::Object* set : override_edits::sets(*session.map()))
   {
      bool is_chosen = chosen && set->get("name").is(*chosen);

      for (const json::Object* entry : set->objects(override_edits::kCells))
      {
         std::optional<Cell> cell = override_edits::cell_of(*entry);

         if (cell && is_chosen)
         {
            marks.insert_or_assign(*cell, MapMark{kChosenColor, kChosenOpacity, kLetter});
         }
         else if (cell)
         {
            marks.try_emplace(*cell, MapMark{kOtherColor, kOtherOpacity, kLetter});
         }
      }
   }

   return marks;
}

std::optional<std::string> OverrideTool::describe(Cell cell, const MapSession& session) const
{
   std::vector<std::string> found;

   if (session.map() == nullptr)
   {
      return std::nullopt;
   }

   for (const json::Object* set : override_edits::sets(*session.map()))
   {
      for (const json::Object* entry : set->objects(override_edits::kCells))
      {
         if (override_edits::cell_of(*entry) == cell)
         {
            found.push_back(message("override set ", set->text_or("name", ""), ": layer ",
                                    override_edits::layer_of(*entry), " -> ", override_edits::shown(*entry, "None")));
         }
      }
   }

   return found.empty() ? std::nullopt : std::optional(join(found, "; "));
}

} // namespace jasper
