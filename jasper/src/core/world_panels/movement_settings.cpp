/// @file
/// See movement_settings.h.
#include "world_panels/movement_settings.h"

#include <array>

#include "compilers/object_compiler.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/object_checks.h"
#include "world_edits/object_edits.h"
#include "worlds/direction.h"

namespace jasper::movement_settings
{

namespace
{

/// The settings' key in an object or page.
constexpr const char* kSettings = "movement_args";
constexpr const char* kChoices = "choices";
constexpr const char* kLegs = "legs";
constexpr const char* kAnyClass = "any cell it may enter";

/// A setting that is on or off, with its label.
struct Switch
{
   const char* key;
   const char* label;
};

/// In the order they are shown.
constexpr std::array<Switch, 3> kSwitches = {{
   {"watch_runner", "Turns to a running player in its sight"},
   {"clockwise", "Turns clockwise"},
   {"keep_facing", "Keeps a facing a script gives it"},
}};

/// Makes the controls of one object's settings.
class Controls
{
public:
   Controls(const json::Object& object, const std::string& movement, std::function<void(const json::Value&)> set)
      : takes_(object_checks::settings_of(movement)),
        given_(object.child(kSettings) != nullptr ? *object.child(kSettings) : json::Object()),
        set_(std::move(set))
   {
   }

   bool takes(const char* key) const
   {
      return takes_.contains(key);
   }

   void add_choice(const std::string& label, const char* key, const std::vector<std::string>& names,
                   const std::string& missing, const char* tip = "")
   {
      if (takes(key))
      {
         nodes.push_back(nodes::choice(label, names, given_.text_or(key, missing),
                                       [change = changing(key, missing)](const std::string& picked) { change(picked); })
                            .with({.tip = tip}));
      }
   }

   void add_switch(const Switch& one)
   {
      if (takes(one.key))
      {
         nodes.push_back(nodes::check(one.label, given_.get(one.key) == json::Value(true),
                                      [change = changing(one.key, false)](bool is_on) { change(is_on); }));
      }
   }

   /// A choice for each direction of a list.
   /// @param missing  the list that isn't stored
   void add_directions(const std::string& label, const char* key, const json::Value& missing)
   {
      std::vector<std::string> names = listed(key);
      std::vector<Node> choices;

      for (size_t i = 0; i < names.size(); i++)
      {
         choices.push_back(nodes::choice(message(label, " ", i + 1), direction::names(), names[i],
                                         [change = changing(key, missing), names, i](const std::string& picked)
         {
            std::vector<std::string> changed = names;
            changed[i] = picked;
            change(json::Array::of(changed));
         }));
      }

      nodes.push_back(nodes::row(std::move(choices)));
   }

   /// How many directions a turn chooses from, and which.
   void add_choices()
   {
      std::vector<std::string> names = listed(kChoices);
      json::Value all = json::Array::of(direction::names());
      std::vector<std::string> counts = {to_text(object_format::kTwoChoices), to_text(object_format::kLegs)};

      auto resize = [change = changing(kChoices, all), names, counts](const std::string& picked)
      {
         size_t count = picked == counts.front() ? object_format::kTwoChoices : object_format::kLegs;
         std::vector<std::string> changed = names;

         for (size_t i = changed.size(); i < count; i++)
         {
            changed.push_back(direction::names().at(i));
         }

         changed.resize(count);
         change(json::Array::of(changed));
      };

      nodes.push_back(nodes::choice("Choose from", counts, to_text(names.size()), resize)
                         .with({.tip = "A turn draws one of 2 or 4 directions (4 may repeat one, to make it more "
                                       "likely)"}));
      add_directions("Choice", kChoices, all);
   }

   std::vector<Node> nodes;

private:
   /// Changes one setting; its default isn't stored.
   std::function<void(const json::Value&)> changing(const std::string& key, const json::Value& missing) const
   {
      return [given = given_, set = set_, key, missing](const json::Value& value)
      {
         json::Object changed = given;

         if (value == missing)
         {
            changed.remove(key);
         }
         else
         {
            changed.set(key, value);
         }

         set(changed.empty() ? json::Value() : json::Value(changed));
      };
   }

   /// The directions of a list, or all when it is left out.
   std::vector<std::string> listed(const char* key) const
   {
      return given_.get(key).is_null() ? direction::names() : given_.texts(key);
   }

   const std::set<std::string, std::less<>>& takes_;
   json::Object given_;
   std::function<void(const json::Value&)> set_;
};

} // namespace

json::Value initial(const std::string& movement)
{
   bool has_legs = object_checks::settings_of(movement).contains(kLegs);
   return has_legs ? json::Value(json::Object{{kLegs, json::Array::of(direction::names())}}) : json::Value();
}

std::vector<Node> view(const json::Object& object, const std::vector<std::string>& vehicles,
                       std::function<void(const json::Value&)> set)
{
   std::string movement = json::words(object_edits::value(object, "movement"));
   Controls controls(object, movement, std::move(set));

   if (controls.takes(kChoices))
   {
      controls.add_choices();
   }

   if (controls.takes(kLegs))
   {
      controls.add_directions("Leg", kLegs, nullptr);
   }

   std::vector<std::string> classes = vehicles;
   classes.insert(classes.begin(), kAnyClass);

   controls.add_choice("Delays", "delays", object_format::delays(), object_format::delays().front(),
                       "medium: 32 to 128 frames between turns; short: 32 to 80");
   controls.add_choice("Mirrors a player facing", "facing", direction::names(), "up",
                       "The player's moves are turned by the angle from the player's facing at the start to this one");
   controls.add_choice("Keeps to", "keep_to", classes, kAnyClass, "The movement mode whose terrain it keeps to");
   controls.add_choice("Pace", "pace", object_format::paces(), "walk");

   for (const Switch& one : kSwitches)
   {
      controls.add_switch(one);
   }

   return std::move(controls.nodes);
}

} // namespace jasper::movement_settings
