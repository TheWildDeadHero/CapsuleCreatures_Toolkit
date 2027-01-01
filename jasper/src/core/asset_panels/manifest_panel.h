/// @file
/// What the manifest reads besides its own assets: included manifests, text tables and languages.
#pragma once

#include <map>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"

namespace jasper
{

class ManifestPanel : public AssetPanel
{
public:
   explicit ManifestPanel(AssetSession& session);

   Node view() override;
   void documents_changed() override;

private:
   /// One of the lists of files.
   /// @param added  the name of the step that adds a file
   Node file_list(const std::string& key, const std::string& heading, const std::string& added);
   Node languages_view();
   Node language_choice(const std::string& key, const std::string& label, const std::vector<std::string>& known,
                        const std::string& tip);

   /// The tables the manifest reaches, and the texts each language lacks.
   std::string reached_tables() const;
   void check();

   std::map<std::string, std::string> chosen_;   ///< The chosen file by list; empty: none.
   std::string reached_;
   std::string result_ = "Check runs the engine's asset compiler over the whole manifest.";
   bool is_refused_ = false;
};

} // namespace jasper
