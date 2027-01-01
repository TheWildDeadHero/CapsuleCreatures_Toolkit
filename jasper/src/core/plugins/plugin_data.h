/// @file
/// The plugins' data in an open game: the blocks on its records, edited as other changes are.
#pragma once

#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "documents/workspace.h"
#include "json/value.h"
#include "ordered_map.h"
#include "plugins/connector_schema.h"
#include "plugins/plugin_records.h"

namespace jasper
{

/// What a plugin's connector declares.
struct Connector
{
   std::string id;                       ///< The plugin's id.
   std::string title;                    ///< Its name for the user.
   OrderedMap<ConnectorField> points;    ///< The attach points and the block that goes on their records.

   /// Reads what plugin_host.py gives for a connector.
   static Connector of(const json::Object& described);
};

/// A block to give a record, or nothing to take it away.
struct BlockChange
{
   std::string point;
   std::string name;
   std::optional<json::Object> block;
};

class PluginData
{
public:
   /// @param project     the game's project manifest
   /// @param workspace   the game's documents
   /// @param connectors  the plugins with a connector
   PluginData(std::shared_ptr<Document> project, std::shared_ptr<Workspace> workspace,
              std::vector<Connector> connectors);
   PluginData(const PluginData&) = delete;
   PluginData& operator=(const PluginData&) = delete;

   const std::vector<Connector>& connectors() const;

   /// The records of an attach point; for a cell the maps.
   std::vector<PluginRecord> targets(const std::string& point) const;

   /// A record by its name; throws DocumentError when there is none.
   PluginRecord target(const std::string& point, const std::string& name) const;

   /// The names a reference of a kind can have.
   std::vector<std::string> names(const std::string& kind) const;

   /// The document a record is in. It stays open as long as this.
   Document& document(const PluginRecord& record);

   /// The documents it opened or changed.
   const std::vector<std::shared_ptr<Document>>& documents() const;

   /// Puts what a plugin's own code made of whole files into their documents.
   /// @param changed  the files' new values by path
   void take(const json::Object& changed, const std::string& label);

   /// The block on a record, or null.
   json::Value get(const std::string& plugin, const std::string& point, const std::string& name);

   /// The records that have a plugin's block; cells as MAP@x,y.
   std::vector<std::string> records(const std::string& plugin, const std::string& point) const;

   /// The block a plugin puts on an attach point's records; throws DocumentError when it puts none there.
   const ConnectorField& schema(const std::string& plugin, const std::string& point) const;

   /// What is wrong with a block, a line for each problem.
   std::vector<std::string> problems(const std::string& plugin, const std::string& point,
                                     const json::Value& block) const;

   /// Gives a record a block, or takes it away.
   void set(const std::string& plugin, const BlockChange& change);

   /// Makes several changes as one step.
   /// @return how many records changed
   int apply(const std::string& plugin, const std::vector<BlockChange>& changes, const std::string& label);

   /// The changes a plugin's file asks for, checked; throws DocumentError when one is wrong.
   /// @param answer  what plugin_host.py read from the file
   std::vector<BlockChange> changes_of(const std::string& plugin, const json::Value& answer) const;

   /// Follows a rename in the battle data into the blocks that name the entry.
   /// @param list   the battle data's list, such as "moves"
   /// @param name   its new name, or nothing to only look it up
   /// @param label  what the change is called
   /// @return where the name was found
   std::vector<std::string> follow_battle_rename(const std::string& list, const std::string& old,
                                                 const std::optional<std::string>& name, const std::string& label);

   /// Follows a rename into the blocks that name the thing.
   /// @param kind  what was renamed, such as "map" or "move"
   std::vector<std::string> follow_rename(const std::string& kind, const std::string& old,
                                          const std::optional<std::string>& name, const std::string& label);

private:
   Document& document(const std::filesystem::path& path);

   /// What a file holds, with unsaved changes; nothing when it cannot be read.
   std::optional<json::Object> read(const std::filesystem::path& path) const;

   std::shared_ptr<Document> project_;
   std::shared_ptr<Workspace> workspace_;
   std::vector<Connector> connectors_;
   PluginRecords records_;
   std::vector<std::shared_ptr<Document>> held_;
};

} // namespace jasper
