/// @file
/// See sequence_compiler.h. Here are a stage's tracks: macros, labels and loops.
#include <algorithm>
#include <set>

#include "compilers/manifests.h"
#include "json/json_text.h"
#include "sequences/sequence_compiler.h"
#include "text.h"

namespace jasper
{

using manifests::refuse;
using sequence_format::Operation;

namespace
{

/// The mark of a macro's parameters.
constexpr char kParameterMark = '$';

/// Replaces "$name" texts with a macro call's values.
json::Value filled(const json::Value& value, const json::Object& values)
{
   if (const std::string* text = value.text())
   {
      if (!text->starts_with(kParameterMark) || *text == sequence_format::kItem)
      {
         return value;
      }

      const json::Value* found = values.find(text->substr(1));

      if (found == nullptr)
      {
         refuse("macro parameter ", *text, " not supplied");
      }

      return *found;
   }

   if (const json::Object* fields = value.object())
   {
      json::Object made;

      for (const auto& [key, entry] : *fields)
      {
         made.set(key, filled(entry, values));
      }

      return made;
   }

   if (const json::Array* listed = value.array())
   {
      json::Array made;

      for (const json::Value& entry : *listed)
      {
         made.add(filled(entry, values));
      }

      return made;
   }

   return value;
}

/// A track's commands while it is compiled, with the labels and loops they are in.
class Track
{
public:
   std::vector<SequenceCommand> commands;

   explicit Track(std::string where) : where_(std::move(where))
   {
   }

   void add_label(const json::Value& name, const std::string& place)
   {
      if (find_label(name) != nullptr)
      {
         refuse(place, ": label ", json::repr(name), " defined twice");
      }

      labels_.push_back({name, commands.size()});
   }

   void add_jump(const json::Value& label, const std::string& place)
   {
      jumps_.push_back({commands.size(), label, place});
   }

   void open_loop(const std::string& name, const std::string& place)
   {
      if (loops_.size() >= static_cast<size_t>(sequence_format::kMaxLoopDepth))
      {
         refuse(place, ": loops nested deeper than ", sequence_format::kMaxLoopDepth);
      }

      loops_.push_back({commands.size(), name});
   }

   void close_loop(const std::string& place)
   {
      if (loops_.empty())
      {
         refuse(place, ": next without repeat/for_each");
      }

      Loop loop = loops_.back();
      loops_.pop_back();

      if (!has_wait(loop.at + 1, commands.size()))
      {
         refuse(place, ": ", loop.name, " body has no wait (would run in zero time)");
      }

      // The loop's start knows where to go on after it.
      commands[loop.at].c = static_cast<int64_t>(commands.size()) + 1;
      commands.push_back({Operation::Next});
   }

   bool is_in_list_loop() const
   {
      return std::ranges::any_of(loops_, [](const Loop& loop) { return loop.name == "for_each"; });
   }

   /// Closes the track and joins its jumps to their labels.
   void finish()
   {
      if (!loops_.empty())
      {
         refuse(where_, ": ", loops_.back().name, " without next");
      }

      if (commands.empty() || !ends(commands.back().operation))
      {
         commands.push_back({Operation::End});
      }

      for (const Jump& jump : jumps_)
      {
         const Label* label = find_label(jump.label);

         if (label == nullptr)
         {
            refuse(jump.place, ": unknown label ", json::repr(jump.label));
         }

         commands[jump.at].b = static_cast<int64_t>(label->at);

         // A jump back needs a wait on its way, or the track would never pause.
         if (label->at <= jump.at && !has_wait(label->at, jump.at))
         {
            refuse(jump.place, ": loop back to ", json::repr(jump.label), " has no wait (would spin forever)");
         }
      }
   }

private:
   struct Label
   {
      json::Value name;
      size_t at;
   };

   struct Jump
   {
      size_t at;
      json::Value label;
      std::string place;
   };

   struct Loop
   {
      size_t at;
      std::string name;
   };

   static bool ends(Operation operation)
   {
      return operation == Operation::End || operation == Operation::Jump || operation == Operation::Goto;
   }

   const Label* find_label(const json::Value& name) const
   {
      auto found = std::ranges::find(labels_, name, &Label::name);
      return found != labels_.end() ? &*found : nullptr;
   }

   bool has_wait(size_t first, size_t end) const
   {
      auto begin = commands.begin();
      return std::any_of(begin + static_cast<ptrdiff_t>(first), begin + static_cast<ptrdiff_t>(end),
                         [](const SequenceCommand& command) { return command.waits(); });
   }

   std::string where_;
   std::vector<Label> labels_;
   std::vector<Jump> jumps_;
   std::vector<Loop> loops_;
};

} // namespace

std::vector<json::Value> SequenceCompiler::expanded(const json::Array& track, const std::string& where, int depth)
{
   if (depth > sequence_format::kMaxMacroDepth)
   {
      refuse(where, ": macros nested more than ", sequence_format::kMaxMacroDepth, " deep (recursive?)");
   }

   std::vector<json::Value> commands;

   for (size_t n = 0; n < track.size(); n++)
   {
      const json::Object* call = track[n].object();

      if (call == nullptr || !call->get("op").is("use"))
      {
         commands.push_back(track[n]);
         continue;
      }

      json::Array body(macro_body(*call, message(where, " cmd ", n)));
      std::string inside = message(where, " > macro ", *call->text("macro"));
      std::vector<json::Value> written = expanded(body, inside, depth + 1);
      commands.insert(commands.end(), written.begin(), written.end());
   }

   return commands;
}

std::vector<json::Value> SequenceCompiler::macro_body(const json::Object& call, const std::string& where)
{
   const std::string* name = call.text("macro");
   const json::Object* macro = name != nullptr ? macros_.child(*name) : nullptr;

   if (macro == nullptr)
   {
      refuse(where, ": unknown macro ", json::repr(call.get("macro")));
   }

   json::Object values = call;
   values.remove("op");
   values.remove("macro");
   const json::Array* listed = macro->array("params");
   json::Array parameters = listed != nullptr ? *listed : json::Array();
   std::vector<std::string> names = parameters.texts();
   std::vector<std::string> given = values.keys();

   // Names only: a parameter that is a number fits no call.
   bool are_names = names.size() == parameters.size();
   std::set<std::string> wanted(names.begin(), names.end());

   if (!are_names || std::set<std::string>(given.begin(), given.end()) != wanted)
   {
      std::string known = are_names ? sequence_values::listed({wanted.begin(), wanted.end()}) : json::repr(parameters);
      refuse(where, ": macro ", json::repr(*name), " takes ", known, ", got ", sequence_values::listed(given));
   }

   expansions_++;
   std::string tag = message("#", expansions_);
   std::vector<json::Value> labels;

   for (const json::Object* command : macro->objects("body"))
   {
      if (command->get("op").is("label"))
      {
         labels.push_back(command->get("name"));
      }
   }

   std::vector<json::Value> body;

   for (const json::Value& entry : *macro->array("body"))
   {
      body.push_back(filled(entry, values));
   }

   for (json::Value& entry : body)
   {
      json::Object* command = entry.edit_object();
      const std::string* operation = command != nullptr ? command->text("op") : nullptr;

      if (operation == nullptr)
      {
         continue;
      }

      bool is_jump = *operation == "jump" || *operation == "if";

      if (*operation == "label")
      {
         command->set("name", json::words(command->get("name")) + tag);
      }
      else if (is_jump && std::ranges::find(labels, command->get("to")) != labels.end())
      {
         command->set("to", json::words(command->get("to")) + tag);
      }
   }

   return body;
}

SequenceCompiler::Commands SequenceCompiler::compile_track(const json::Value& value, const std::string& where)
{
   if (value.array() == nullptr)
   {
      refuse(where, ": expected a list of commands");
   }

   Track track(where);
   std::vector<json::Value> given = expanded(*value.array(), where);

   for (size_t n = 0; n < given.size(); n++)
   {
      std::string place = message(where, " cmd ", n);
      const json::Object* command = given[n].object();

      if (command == nullptr || !command->contains("op"))
      {
         refuse(place, ": command must be an object with 'op'");
      }

      const std::string* name = command->text("op");
      auto known = sequence_format::command_keys().find(name != nullptr ? *name : "");

      if (known == sequence_format::command_keys().end())
      {
         refuse(place, ": unknown op ", json::repr(command->get("op")));
      }

      std::vector<std::string> unknown = command->keys();
      std::erase_if(unknown, [&](const std::string& key) { return key == "op" || known->second.contains(key); });

      if (!unknown.empty())
      {
         refuse(place, ": unknown keys ", sequence_values::listed(unknown), " for ", *name);
      }

      if (*name == "label")
      {
         track.add_label(command->get("name"), place);
         continue;
      }

      if (*name == "next")
      {
         track.close_loop(place);
         continue;
      }

      if (*name == "repeat" || *name == "for_each")
      {
         track.open_loop(*name, place);
      }
      else if (*name == "jump" || *name == "if")
      {
         track.add_jump(command->get("to"), place);
      }

      if (command->get("asset").is(sequence_format::kItem) && !track.is_in_list_loop())
      {
         refuse(place, ": $item used outside for_each");
      }

      Commands made = encoded(*name, *command, place);
      track.commands.insert(track.commands.end(), made.begin(), made.end());
   }

   track.finish();
   return std::move(track.commands);
}

} // namespace jasper
