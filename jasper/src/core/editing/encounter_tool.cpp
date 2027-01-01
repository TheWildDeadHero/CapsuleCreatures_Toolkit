/// @file
/// See encounter_tool.h.
#include "editing/encounter_tool.h"

#include <array>
#include <cmath>
#include <format>
#include <limits>

#include "compilers/encounter_compiler.h"
#include "editing/map_session.h"
#include "text.h"
#include "world_edits/encounter_words.h"
#include "worlds/map_cells.h"

namespace jasper
{

namespace
{

constexpr const char* kPaint = "Paint encounters in slot";
constexpr const char* kClear = "Take encounters off";

/// @name How marks look
///@{
constexpr float kOpacity = 0.47f;
constexpr float kEmptyOpacity = 0.59f;

/// The color of a slot in which a step rolls nothing.
constexpr Rgb kEmptyColor = {230, 40, 40};

/// From one slot's hue to the next one's, as part of the circle (the golden ratio's): neighbours look far apart.
constexpr double kHueStep = 0.381966;
constexpr double kSaturation = 0.75;
constexpr double kBrightness = 0.95;
///@}

/// A slot's color: its hue at a fixed saturation and brightness.
Rgb color_of(int slot)
{
   constexpr size_t kSectors = 6;
   double hue = std::fmod(slot * kHueStep, 1.0) * static_cast<double>(kSectors);
   double part = hue - std::floor(hue);

   auto channel = [](double strength)
   {
      return static_cast<uint8_t>(strength * std::numeric_limits<uint8_t>::max());
   };

   uint8_t high = channel(kBrightness);
   uint8_t low = channel(kBrightness * (1 - kSaturation));
   uint8_t falling = channel(kBrightness * (1 - kSaturation * part));
   uint8_t rising = channel(kBrightness * (1 - kSaturation * (1 - part)));

   // The sixths of the circle, from red over green and blue back to red.
   std::array<Rgb, kSectors> sixths = {{{high, rising, low}, {falling, high, low}, {low, high, rising},
                                        {low, falling, high}, {rising, low, high}, {high, low, falling}}};
   return sixths.at(static_cast<size_t>(hue));
}

} // namespace

std::string EncounterTool::id() const
{
   return kId;
}

std::string EncounterTool::title() const
{
   return "Encounters";
}

std::string EncounterTool::tip() const
{
   return "Paint encounter cells in the chosen slot (each slot rolls its own tables: the Encounters tab), or take "
          "encounters off. Drag for a line, with Shift for a rectangle. The marks show each cell's slot, red where a "
          "step rolls nothing";
}

bool EncounterTool::takes_drags() const
{
   return true;
}

Node EncounterTool::settings(std::function<void()> changed)
{
   auto choose = [this, changed](const std::string& picked)
   {
      does_paint_ = picked == kPaint;
      changed();
   };

   auto set_slot = [this, changed](int64_t slot)
   {
      slot_ = static_cast<int>(slot);
      changed();
   };

   return nodes::row({
      nodes::choice("Drag", {kPaint, kClear}, does_paint_ ? kPaint : kClear, choose),
      nodes::number("Slot", slot_, 0, encounter_compiler::kMaxSlots - 1, set_slot)
         .with({.tip = "Which of the map's encounter tables these cells use", .enabled = does_paint_}),
   });
}

void EncounterTool::apply(const std::vector<Cell>& cells, MapSession& session)
{
   if (session.map() == nullptr)
   {
      return;
   }

   std::vector<Cell> painted;

   for (Cell cell : cells)
   {
      if (map_cells::is_painted(*session.map(), cell))
      {
         painted.push_back(cell);
      }
   }

   if (painted.empty())
   {
      session.say("Encounters go on painted cells: paint a metatile there first");
      return;
   }

   std::string label = does_paint_ ? message("Encounters (slot ", slot_, ")") : "No encounters";

   session.edit_map(label, [&](json::Object& map)
   {
      for (Cell cell : painted)
      {
         map_cells::set_attribute(map, cell, AttributeField::Encounter, does_paint_ ? 1 : 0);
         map_cells::set_attribute(map, cell, AttributeField::Slot, does_paint_ ? slot_ : 0);
      }
   });
}

MapMarks EncounterTool::marks(const MapSession& session) const
{
   MapMarks marks;

   if (session.map() == nullptr)
   {
      return marks;
   }

   std::set<int> rolling = encounter_words::rolling_slots(session.world(), *session.map_name());

   for (const auto& [slot, cells] : encounter_words::cells(*session.map()))
   {
      // One hexadecimal digit fits the smallest cell.
      std::string text = std::format("{:X}", slot);
      MapMark mark = rolling.contains(slot) ? MapMark{color_of(slot), kOpacity, text}
                                            : MapMark{kEmptyColor, kEmptyOpacity, text};

      for (Cell cell : cells)
      {
         marks.insert_or_assign(cell, mark);
      }
   }

   return marks;
}

std::optional<std::string> EncounterTool::describe(Cell cell, const MapSession& session) const
{
   std::optional<int> slot = session.map() != nullptr
                                ? encounter_words::slot_of(map_cells::get_attribute(*session.map(), cell))
                                : std::nullopt;
   return slot ? std::optional(encounter_words::describe_slot(session.world(), *session.map_name(), *slot))
               : std::nullopt;
}

} // namespace jasper
