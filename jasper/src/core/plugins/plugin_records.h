/// @file
/// The records of a game that plugins attach data to, and that data: "ext" of a record, "cell_ext" of a map.
#pragma once

#include <cstdint>
#include <filesystem>
#include <functional>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "documents/document.h"
#include "json/value.h"
#include "ordered_map.h"
#include "pages/project_manifest.h"

namespace jasper
{

/// The attach points a program needs to tell apart.
namespace attach_points
{

inline constexpr const char* kProject = "project";
inline constexpr const char* kWorld = "world";
inline constexpr const char* kMap = "map";
inline constexpr const char* kCell = "cell";
inline constexpr const char* kLayer = "layer";

/// Every attach point and where its data is.
const OrderedMap<std::string>& all();

} // namespace attach_points

/// A record of the game a plugin's data can go on.
struct PluginRecord
{
   using Cell = std::pair<int64_t, int64_t>;

   std::string point;                 ///< The attach point, such as "species" or "map".
   std::string name;                  ///< Its name; "MAP/BG" for a layer, "MAP@x,y" for a cell.
   std::filesystem::path path;        ///< The file it is in.
   std::string list = {};             ///< The list of the file it is an entry of; empty: it is the file itself.
   size_t index = 0;                  ///< Its place in the list.
   std::optional<Cell> cell = {};     ///< A cell's x and y.
};

class PluginRecords
{
public:
   /// Gives what a file holds, with unsaved changes, or nothing when it cannot be read.
   using Reader = std::function<std::optional<json::Object>(const std::filesystem::path&)>;

   /// @param project  the game's project manifest, which must outlive this
   PluginRecords(const Document& project, Reader read);

   /// The records of an attach point; for a cell the maps. Throws DocumentError when there is no such point.
   std::vector<PluginRecord> all(const std::string& point) const;

   /// A record by its name; throws DocumentError when there is none.
   PluginRecord find(const std::string& point, const std::string& name) const;

   /// The names a reference of a kind can have.
   std::vector<std::string> names(const std::string& kind) const;

   /// Splits the name of a cell into the map's and its place; throws DocumentError when it is none.
   static std::pair<std::string, PluginRecord::Cell> parse_cell(const std::string& name);

   /// A plugin's data of a record, or null.
   /// @param file  what the record's file holds
   static json::Value get(const json::Object& file, const PluginRecord& record, const std::string& plugin);

   /// Gives a record a plugin's data, or takes it away. Only inside an edit of the file's document.
   static void set(json::Object& file, const PluginRecord& record, const std::string& plugin,
                   const std::optional<json::Object>& block);

   /// The cells of a map that have a plugin's data.
   static std::vector<PluginRecord::Cell> cells(const json::Object& map, const std::string& plugin);

private:
   const std::filesystem::path* file(const std::string& key) const;
   std::vector<std::pair<std::string, std::filesystem::path>> maps() const;

   /// The entries of a file's list whose name is a text.
   /// @param key  the manifest's key for the file
   std::vector<PluginRecord> named(const std::string& point, const std::string& key, const std::string& list,
                                   const std::string& name) const;

   std::vector<PluginRecord> layers() const;

   const Document& project_;
   Reader read_;
   project_manifest::Files files_;
};

} // namespace jasper
