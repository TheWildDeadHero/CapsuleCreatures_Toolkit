/// @file
/// Edits affine animations: their commands, a preview, the steps the engine takes, the C++ header.
#pragma once

#include <filesystem>
#include <functional>
#include <memory>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "asset_panels/frame_bar.h"
#include "assets/animation/affine_picture.h"
#include "assets/animation/affine_run.h"

namespace jasper
{

class AffinePanel : public AssetPanel
{
public:
   /// @name The keys of its controls
   ///@{
   static constexpr const char* kAnimations = "animations";
   static constexpr const char* kName = "name";
   static constexpr const char* kCommands = "commands";
   static constexpr const char* kSteps = "steps";
   static constexpr const char* kProblems = "problems";
   static constexpr const char* kPicture = "picture";
   ///@}

   explicit AffinePanel(AssetSession& session);

   Node view() override;
   void documents_changed() override;
   Document* own_document() override;
   void stop() override;

private:
   const json::Array& animations() const;

   /// The chosen animation, or null.
   const json::Object* current() const;
   const json::Array& commands() const;

   Node file_view();
   Node command_view();
   Node command_table();
   Node preview();
   Node step_view();

   void start_new();
   void use(const std::shared_ptr<Document>& opened);
   void ask_file();
   void ask_save();
   void save_to(const std::filesystem::path& path);
   void ask_export();

   void simulate();
   void choose(size_t animation, size_t command);

   /// Changes the list of animations.
   bool change(const std::string& label, const std::function<void(std::vector<json::Value>& all)>& edits) const;

   /// Changes the commands of the chosen animation.
   bool change_commands(const std::string& label,
                        const std::function<void(std::vector<json::Value>& all)>& edits) const;

   void add_animation();
   void rename(const std::string& name) const;
   void add_command();
   void move_command(int by);
   void set_cell(size_t row, size_t column, const std::string& text) const;

   std::shared_ptr<Document> affine_;
   bool is_new_ = false;              ///< Whether the file was never saved.
   size_t animation_ = 0;
   size_t command_ = 0;
   std::string added_kind_;
   std::string shape_;
   bool is_double_ = true;
   int step_count_ = affine_run::kDefaultSteps;
   std::vector<AffineStep> steps_;
   FrameBar bar_;
};

} // namespace jasper
