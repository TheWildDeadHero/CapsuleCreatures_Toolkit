/// @file
/// See command_form.h.
#include "plugin_panels/command_form.h"

#include <algorithm>

#include "collections.h"
#include "text.h"

namespace jasper
{

namespace
{

/// Lines of a field that takes any number of values, one on each.
constexpr float kListLines = 3;
constexpr float kFieldWidth = 40;

/// A flag and its value; joined where that is possible, so the value may start with a dash.
std::vector<std::string> with_value(const std::string& flag, const std::string& value)
{
   return flag.starts_with("--") ? std::vector<std::string>{message(flag, "=", value)}
                                 : std::vector<std::string>{flag, value};
}

} // namespace

CommandForm::CommandForm(PluginCommand command) : command_(std::move(command))
{
}

std::string CommandForm::title() const
{
   return message(command_.group, " ", command_.name);
}

std::vector<std::string> CommandForm::missing() const
{
   std::vector<std::string> found;

   for (size_t i = 0; i < command_.arguments.size(); i++)
   {
      if (command_.arguments[i].is_required && values_of(i).empty())
      {
         found.push_back(command_.arguments[i].name);
      }
   }

   return found;
}

std::vector<std::string> CommandForm::arguments() const
{
   std::vector<std::string> flags;
   std::vector<std::string> lists;
   std::vector<std::string> placed;

   for (size_t i : switched_on_)
   {
      flags.push_back(*command_.arguments[i].flag);
   }

   for (size_t i = 0; i < command_.arguments.size(); i++)
   {
      const CommandArgument& argument = command_.arguments[i];
      std::vector<std::string> values = values_of(i);

      if (!argument.flag)
      {
         append(placed, values);
      }
      else if (argument.kind == ArgumentKind::List && !values.empty())
      {
         // The values of a list end at the next flag.
         lists.push_back(*argument.flag);
         append(lists, values);
      }
      else
      {
         for (const std::string& value : values)
         {
            append(flags, with_value(*argument.flag, value));
         }
      }
   }

   bool looks_like_flag = std::ranges::any_of(placed, [](const std::string& value) { return value.starts_with('-'); });
   bool ends_with_list = !lists.empty() && !placed.empty();
   append(lists, flags);

   if (looks_like_flag || ends_with_list)
   {
      lists.emplace_back("--");
   }

   append(lists, placed);
   return lists;
}

std::vector<std::string> CommandForm::values_of(size_t place) const
{
   auto text = texts_.find(place);

   if (text == texts_.end())
   {
      return {};
   }

   return command_.arguments[place].kind == ArgumentKind::Text
             ? std::vector<std::string>{text->second}
             : kept(lines_of(text->second), [](const std::string& line) { return !line.empty(); });
}

Node CommandForm::view()
{
   std::vector<Node> controls;

   if (!command_.help.empty())
   {
      controls.push_back(nodes::label(command_.help));
   }

   for (size_t i = 0; i < command_.arguments.size(); i++)
   {
      controls.push_back(control(i).with({.tip = command_.arguments[i].help}));
   }

   return nodes::column(std::move(controls));
}

Node CommandForm::control(size_t place)
{
   const CommandArgument& argument = command_.arguments[place];
   std::string label = argument.name + (argument.is_required ? " *" : "");
   auto entered = texts_.find(place);
   std::string text = entered != texts_.end() ? entered->second : "";

   if (argument.kind == ArgumentKind::Switch)
   {
      return nodes::check(argument.flag.value_or(argument.name), switched_on_.contains(place), [this, place](bool is_on)
      {
         if (is_on)
         {
            switched_on_.insert(place);
         }
         else
         {
            switched_on_.erase(place);
         }

         refresh();
      });
   }

   auto put = [this, place](const std::string& given)
   {
      if (given.empty() || given == kLeftOut)
      {
         texts_.erase(place);
      }
      else
      {
         texts_[place] = given;
      }

      refresh();
   };

   if (argument.kind == ArgumentKind::Text && !argument.choices.empty())
   {
      std::vector<std::string> options = {kLeftOut};
      append(options, argument.choices);
      return nodes::choice(label, options, text.empty() ? kLeftOut : text, put).with({.key = argument.name});
   }

   if (argument.kind == ArgumentKind::Text)
   {
      std::string hint = argument.usual ? message(" (default: ", *argument.usual, ")") : "";
      return nodes::text(label + hint, text, put).with({.key = argument.name, .width = kFieldWidth});
   }

   std::string choices = argument.choices.empty() ? "" : message(": ", join(argument.choices, ", "));
   return nodes::column({nodes::label(message(label, " (one on each line", choices, ")")),
                         nodes::lines(text, put).with({.key = argument.name, .width = kFieldWidth,
                                                       .height = kListLines})});
}

} // namespace jasper
