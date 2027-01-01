/// @file
/// A game's own commands of the engine's virtual machines, as its build reads them.
#pragma once

#include <functional>
#include <memory>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "assets/extensions/vm_extensions.h"

namespace jasper
{

class VmExtensionsPanel : public AssetPanel
{
public:
   /// The key of the table of commands.
   static constexpr const char* kOps = "ops";

   explicit VmExtensionsPanel(AssetSession& session);

   Node view() override;

private:
   Node files_view();
   Node ops_view();
   Node details();
   std::vector<const VmRow*> shown_rows() const;

   /// Reads files and shows them.
   void load(const VmExtensions::Files& files);

   /// Changes what the table shows.
   void pick(const std::function<void()>& change);
   void ask_game();
   void open_game(const std::vector<std::string>& folders);

   VmExtensions::Files files_;
   std::unique_ptr<VmExtensions> extensions_;   ///< Null until something was read.
   std::string table_;                          ///< Empty: every one.
   size_t filter_ = 0;
   std::string search_;
   size_t row_ = 0;
};

} // namespace jasper
