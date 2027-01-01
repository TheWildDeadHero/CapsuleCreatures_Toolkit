/// @file
/// The Interactions tab: the world's cell interaction rules, and a form that adds and changes them.
#pragma once

#include <string>
#include <vector>

#include "world_edits/world_scripts.h"
#include "world_panels/world_panel.h"

namespace jasper
{

class InteractionsPanel : public WorldPanel
{
public:
   /// @param scripts  the names rules may use; it must outlive the panel
   InteractionsPanel(World& world, WorldScripts& scripts);

   /// The key of the table of rules.
   static constexpr const char* kRules = "rules";

   Node view() override;

private:
   Node rules_view();
   Node form_view();

   /// A choice of the form.
   /// @param none  stands for a condition left out (empty: the field must be given)
   Node choice(const std::string& label, const char* key, std::vector<std::string> options, const std::string& none);
   Node check(const std::string& label, const char* key);

   /// A text of the form that may be picked from names.
   Node name_field(const std::string& label, const char* key, const std::vector<std::string>& names);

   void pick(int index);
   void add();
   void apply();
   void remove();
   void move(int delta);

   WorldScripts& scripts_;

   /// The chosen rule (-1: none).
   int selected_ = -1;

   /// The form's rule.
   json::Object form_;
};

} // namespace jasper
