/// @file
/// See bestiary_names.h.
#include "compilers/bestiaries/bestiary_names.h"

#include <map>

#include "collections.h"
#include "compilers/bestiaries/bestiary_compiler.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "json/json_text.h"

namespace jasper::bestiaries
{

namespace
{

using Numbered = ScriptBestiary::Names;

Numbered numbered(const std::vector<std::string>& names, int first = 0)
{
   Numbered made;

   for (const std::string& name : names)
   {
      made.emplace_back(name, first++);
   }

   return made;
}

/// A name as part of a constant.
std::string constant_part(const std::string& name)
{
   std::string made;

   for (char c : name)
   {
      bool is_lower = c >= 'a' && c <= 'z';

      if (is_lower || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9'))
      {
         made += is_lower ? static_cast<char>(c - 'a' + 'A') : c;
      }
      else if (!made.empty() && made.back() != '_')
      {
         made += '_';
      }
   }

   if (made.ends_with('_'))
   {
      made.pop_back();
   }

   return made.empty() || (made.front() >= '0' && made.front() <= '9') ? "N" + made : made;
}

/// Collects constants, each from one name only.
class Constants
{
public:
   explicit Constants(const std::string& where) : where_(where)
   {
   }

   void add_all(const std::string& prefix, const std::string& what, const Numbered& names)
   {
      for (const auto& [name, number] : names)
      {
         add(message("BESTIARY_", prefix, "_", constant_part(name)), number, message(what, " ", json::repr(name)));
      }
   }

   void add_owned(const std::string& prefix, const std::string& what, const std::string& owner,
                  const std::vector<std::string>& names)
   {
      for (const auto& [name, number] : numbered(names))
      {
         add(message("BESTIARY_", prefix, "_", constant_part(owner), "_", constant_part(name)), number,
             message(what, " ", owner, ".", name));
      }
   }

   void set_count(const std::string& name, size_t count)
   {
      made_[message("NUM_BESTIARY_", name)] = static_cast<int>(count);
   }

   std::map<std::string, int> take()
   {
      return std::move(made_);
   }

private:
   void add(const std::string& constant, int number, const std::string& what)
   {
      auto [known, is_new] = named_by_.try_emplace(constant, what);

      if (!is_new)
      {
         refuse(where_, ": ", what, " and ", known->second, " both give the identifier ", constant);
      }

      made_[constant] = number;
   }

   const std::string& where_;
   std::map<std::string, int> made_;
   std::map<std::string, std::string> named_by_;
};

} // namespace

Names Names::load(const std::filesystem::path& path, const ManifestSources& sources)
{
   std::string where = path.filename().string();
   json::Object data = bestiaries::load(path, sources);
   std::vector<Entry> entries = read_entries(data.get(kEntries), where);
   std::vector<Parameter> parameters = Parameter::read(data.get(kParameters), where);
   std::vector<Function> functions = read_functions(data.get(kFunctions), where);

   Names made;
   ScriptBestiary& scripts = made.scripts;
   scripts.entries = numbered(mapped(entries, &Entry::key), 1);
   scripts.parameters = numbered(mapped(parameters, &Parameter::name));
   scripts.saved_parameters = mapped(kept(parameters, &Parameter::is_saved), &Parameter::name);
   scripts.functions = numbered(mapped(functions, &Function::name), kFunctionSubject);
   scripts.dexes = numbered(mapped(read_dexes(data.get(kDexes), entries, where), &Dex::name));
   scripts.areas = numbered(mapped(read_areas(data.get(kAreas), where, nullptr), &Area::name));

   const Function* habitat = function_of(functions, kHabitat);
   const Function* research = function_of(functions, kResearch);
   size_t levels = 0;

   if (habitat != nullptr)
   {
      made.tiers = mapped(habitat->tiers, &RarityTier::name);
   }

   if (research != nullptr)
   {
      made.tasks = mapped(research->source.objects(kTasks),
                          [](const json::Object* task) { return json::words(task->get(kName)); });
      const json::Array* listed = research->source.array(kLevels);
      levels = listed != nullptr ? listed->size() : 0;
   }

   Constants constants(where);
   constants.add_all("PARAM", "parameter", scripts.parameters);

   for (const Parameter& parameter : parameters)
   {
      constants.add_owned("CHOICE", "choice", parameter.name, parameter.choices);
      constants.add_owned("FLAG", "flag", parameter.name, parameter.flags);
   }

   constants.add_all("DEX", "dex", scripts.dexes);
   constants.add_all("AREA", "area", scripts.areas);
   constants.add_all("ENTRY", "entry", scripts.entries);
   constants.add_all("FUNCTION", "function", scripts.functions);
   constants.add_owned("TIER", "tier", habitat != nullptr ? habitat->name : "", made.tiers);
   constants.add_all("TASK", "task", numbered(made.tasks));
   constants.set_count("PARAMS", scripts.parameters.size());
   constants.set_count("DEXES", scripts.dexes.size());
   constants.set_count("AREAS", scripts.areas.size());
   constants.set_count("ENTRIES", scripts.entries.size());
   constants.set_count("TIERS", made.tiers.size());
   constants.set_count("TASKS", made.tasks.size());
   constants.set_count("RESEARCH_LEVELS", levels);
   scripts.constants = constants.take();
   return made;
}

} // namespace jasper::bestiaries
