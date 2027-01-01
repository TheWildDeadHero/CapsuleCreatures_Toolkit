/// @file
/// The edits of direction grids. Each is refused when the grid does not compile afterwards; each belongs inside the
/// manifest's edit().
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "assets/asset_checks.h"
#include "assets/sprites/sprite_steps.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper
{

class GridEdits
{
public:
   /// Display frames a pose of a new animation stays.
   static constexpr int kNewPeriod = 8;

   /// Settings of an animation by key; null takes one away.
   using Fields = std::vector<std::pair<std::string, json::Value>>;

   /// @param manifest  the manifest; it must outlive this
   GridEdits(Document& manifest, AssetRules rules);

   /// Adds a grid of empty frames.
   /// @param rows         the rows; empty: a standing row and two steps
   /// @param is_mirrored  whether right is left mirrored
   void create(const std::string& key, SpriteSize size, std::vector<std::string> rows = {}, bool is_mirrored = true);

   /// Sets whether right is left mirrored instead of stored.
   /// @return how many stored right frames differed from the mirrored ones and are gone
   size_t set_right_mirrors_left(const std::string& key, bool is_on);

   /// Renames a row; the animations that name it follow.
   void rename_row(const std::string& key, const std::string& old, const std::string& name);

   /// Adds a row at the bottom, a copy of another one.
   /// @param copied  the row it copies, or nothing for the last
   void add_row(const std::string& key, const std::string& name, const std::optional<std::string>& copied = {});

   /// Removes a row, also from the animations that show other rows too.
   void remove_row(const std::string& key, const std::string& name);
   void move_row(const std::string& key, const std::string& name, int delta);

   /// @return the new animation's number
   size_t add_animation(const std::string& key, const json::Object& animation);
   void set_animation(const std::string& key, size_t index, const Fields& fields);
   void remove_animation(const std::string& key, size_t index);

private:
   void check(const json::Object& grid) const;

   /// Changes a copy of a grid, and keeps it when it compiles.
   template <typename Change>
   void change(const std::string& key, const Change& edit);

   /// Puts a grid's frames in another order of rows; a row may be named twice or left out.
   void arrange(json::Object& grid, const std::vector<size_t>& order) const;

   size_t mirror_sheet(json::Object& grid, bool is_on) const;
   json::Value mirrored_frame(const json::Value& value, int w);

   Document& manifest_;
   AssetRules rules_;
};

} // namespace jasper
