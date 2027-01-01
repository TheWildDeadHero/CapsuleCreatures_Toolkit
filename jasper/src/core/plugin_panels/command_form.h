/// @file
/// Asks for the arguments of a plugin's command.
#pragma once

#include <map>
#include <set>
#include <string>
#include <vector>

#include "panels/panel.h"
#include "plugins/contributions.h"

namespace jasper
{

class CommandForm : public Panel
{
public:
   /// What a choice shows for an argument that is not given.
   static constexpr const char* kLeftOut = "(left out)";

   explicit CommandForm(PluginCommand command);

   /// What its dialog is called.
   std::string title() const;

   /// The names of the arguments that must be given and are not.
   std::vector<std::string> missing() const;

   /// The arguments as the command line has them.
   std::vector<std::string> arguments() const;

   Node view() override;

private:
   Node control(size_t place);
   std::vector<std::string> values_of(size_t place) const;

   PluginCommand command_;
   std::map<size_t, std::string> texts_;   ///< What was entered, by the argument's place.
   std::set<size_t> switched_on_;
};

} // namespace jasper
