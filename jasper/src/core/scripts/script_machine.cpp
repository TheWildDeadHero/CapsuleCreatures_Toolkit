/// @file
/// See script_machine.h.
#include "scripts/script_machine.h"

#include <algorithm>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

ScriptMachine::ScriptMachine(const json::Object& manifest)
{
   std::vector<const json::Object*> listed = manifest.objects("ops");
   std::ranges::stable_sort(listed, {}, [](const json::Object* one) { return one->integer("id", 0); });

   for (const json::Object* one : listed)
   {
      auto number = static_cast<int>(operations_.size());

      if (one->integer("id", -1) != number)
      {
         throw ManifestError("the script VM's opcodes must be numbered 0 to n - 1 without gaps");
      }

      operations_.push_back(one->text_or("name", ""));
      numbers_[operations_.back()] = number;
   }

   for (const json::Object* kind : manifest.objects("enums"))
   {
      std::vector<json::Object>& values = kinds_[kind->text_or("name", "")];
      values.clear();

      for (const json::Object* value : kind->objects("values"))
      {
         values.push_back(*value);
      }
   }

   for (const json::Object* group : manifest.objects("constants"))
   {
      for (const json::Object* item : group->objects("items"))
      {
         constants_[item->text_or("name", "")] =
            static_cast<int>(written_number(item->text_or("value", "")).value_or(0));
      }
   }
}

ScriptMachine ScriptMachine::of_engine(const std::filesystem::path& folder)
{
   return ScriptMachine(json::load(folder / kManifest));
}

const std::vector<std::string>& ScriptMachine::operations() const
{
   return operations_;
}

bool ScriptMachine::has(const std::string& operation) const
{
   return numbers_.contains(operation);
}

int ScriptMachine::number(const std::string& operation) const
{
   auto found = numbers_.find(operation);

   if (found == numbers_.end())
   {
      throw ManifestError("the script VM has no opcode " + operation);
   }

   return found->second;
}

std::vector<std::string> ScriptMachine::words(const std::string& kind) const
{
   std::vector<std::string> found;
   auto values = kinds_.find(kind);

   if (values != kinds_.end())
   {
      for (const json::Object& value : values->second)
      {
         found.push_back(value.text_or("word", ""));
      }
   }

   return found;
}

std::map<std::string, json::Value> ScriptMachine::values(const std::string& kind, const std::string& key) const
{
   std::map<std::string, json::Value> found;
   auto values = kinds_.find(kind);

   if (values != kinds_.end())
   {
      for (const json::Object& value : values->second)
      {
         found[value.text_or("word", "")] = value.get(key);
      }
   }

   return found;
}

int ScriptMachine::constant(const std::string& name) const
{
   auto found = constants_.find(name);
   return found != constants_.end() ? found->second : 0;
}

} // namespace jasper
