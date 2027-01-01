/// @file
/// Paints the cells of an override set, and marks the cells every set of the map changes.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "editing/map_extra.h"
#include "json/value.h"

namespace jasper
{

/// What the Override sets tab chose, for it and the map tool.
struct OverrideSelection
{
   std::string map = {};                       ///< The map the set is of.
   std::string set = {};                       ///< The set (empty: none).
   int layer = 0;                              ///< The layer painted on.
   std::optional<std::string> metatile = {};   ///< The metatile painted, or nothing to show none.

   /// The set, if it is one of a map.
   /// @param name  the map's name
   /// @param data  its manifest
   std::optional<std::string> of(const std::string& name, const json::Object& data) const;
};

class OverrideTool : public MapExtra
{
public:
   /// @param selection  shared with the Override sets tab; it must outlive the tool
   explicit OverrideTool(OverrideSelection& selection);

   /// The name of the tool.
   static constexpr const char* kId = "overrides";

   std::string id() const override;
   std::string title() const override;
   std::string tip() const override;
   bool takes_drags() const override;
   Node settings(std::function<void()> changed) override;
   void apply(const std::vector<Cell>& cells, MapSession& session) override;
   MapMarks marks(const MapSession& session) const override;
   std::optional<std::string> describe(Cell cell, const MapSession& session) const override;

private:
   OverrideSelection& selection_;

   /// Whether it takes cells out of the set.
   bool does_erase_ = false;
};

} // namespace jasper
