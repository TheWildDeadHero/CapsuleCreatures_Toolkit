/// @file
/// The Plugin data tab: the data the game's plugins put on its records, with a form for each, checks, previews and
/// files.
#pragma once

#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "plugin_panels/game_plugins.h"
#include "project_panels/project_panel.h"

namespace jasper
{

class PluginDataPanel : public ProjectPanel
{
public:
   /// @name Keys of its controls
   ///@{
   static constexpr const char* kRecords = "records";
   static constexpr const char* kPreview = "preview";
   static constexpr const char* kPreviewText = "preview text";
   static constexpr const char* kFormat = "format";
   static constexpr const char* kProblems = "data problems";
   ///@}

   /// @param plugins    the open game's plugins, which must outlive the panel
   /// @param shown_map  gives the name of the map the World page shows, or nothing
   PluginDataPanel(Document& project, GamePlugins& plugins, std::function<std::optional<std::string>()> shown_map);

   Node view() override;

   /// The file of the chosen record.
   Document* own_document() override;

private:
   /// A problem a connector's own check found.
   struct Problem
   {
      std::string severity;
      std::string plugin;
      std::string message;
      std::string point;
      std::string name;
   };

   /// @name What is chosen
   ///@{
   /// Chooses what is there where nothing is chosen, or what was chosen is gone.
   void choose_first(const PluginData& data);
   const Connector& connector(const PluginData& data) const;
   std::vector<PluginPreview> previews() const;
   std::vector<PluginFormat> formats() const;

   /// The records of the attach point. Of cells, those with a block and the one that was typed.
   std::vector<std::string> names_of(const PluginData& data) const;

   /// The block on the chosen record, or null.
   json::Value block_of(PluginData& data);
   ///@}

   /// @name Its parts
   ///@{
   std::optional<Node> problem_label() const;
   Node records_view(PluginData& data, const json::Value& block);
   Node cell_row(const PluginData& data);
   Node record_view(PluginData& data, const json::Value& block);
   std::vector<Node> problems_of(const ConnectorField& schema, const json::Value& block) const;
   Node preview_view();
   Node files_view();
   ///@}

   void add_block();
   void remove_block();
   void set_field(const std::string& plugin, const std::string& point, const std::string& name, const std::string& key,
                  const std::function<json::Value()>& value);

   /// Asks the plugins' code for the checks and the preview when something they depend on changed.
   void look(const PluginData& data, const json::Value& block);
   void take(const std::vector<PluginAnswer>& answers, const std::optional<PluginPreview>& shown);

   void export_file(const PluginFormat& to);
   void import_file(const PluginFormat& from);

   /// Changes what is chosen and shows it.
   template <typename T>
   std::function<void(const T&)> put(T& place)
   {
      return [this, &place](const T& value)
      {
         place = value;
         refresh();
      };
   }

   GamePlugins& plugins_;
   std::function<std::optional<std::string>()> shown_map_;
   std::string plugin_;
   std::string point_;
   std::string map_;
   std::string record_;
   std::string preview_;
   std::string format_;
   int64_t x_ = 0;
   int64_t y_ = 0;

   /// What the last answer was asked for; empty before the first.
   std::string asked_;
   bool is_asking_ = false;
   std::string preview_text_;
   std::vector<Problem> found_;
   std::string check_problem_;
};

} // namespace jasper
