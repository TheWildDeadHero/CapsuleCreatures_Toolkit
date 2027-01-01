/// @file
/// See bestiary_compiler.h.
#include "compilers/bestiaries/bestiary_compiler.h"

#include <algorithm>

#include "collections.h"
#include "compilers/bestiaries/bestiary_values.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "compilers/species.h"
#include "files.h"
#include "json/json_text.h"

namespace jasper::bestiaries
{

namespace
{

constexpr const char* kExtensionKey = "ext";

/// Reads a bestiary's parts in the order the engine reads them, as that decides which problem is told first.
class Compiler
{
public:
   Compiler(const std::filesystem::path& path, const Options& options)
      : options_(options), where_(path.filename().string()), data_(load(path, options.sources))
   {
      made_.entries = read_entries(data_.get(kEntries), where_);

      if (const json::Value& stated = options.dex_entries; !stated.is_null() && !(stated == count_of(made_.entries)))
      {
         refuse(where_, ": the project's dex has ", json::words(stated), " entries but the bestiary has ",
                made_.entries.size(),
                "; leave \"dex\" out of project.json (the bestiary gives it) or make them agree");
      }

      if (options.world)
      {
         world_.emplace(real_path(*options.world), options.sources);
      }

      made_.areas = read_areas(data_.get(kAreas), where_, world_ ? &world_->map_names() : nullptr);
      made_.dexes = read_dexes(data_.get(kDexes), made_.entries, where_);
      made_.functions = read_functions(data_.get(kFunctions), where_);
      made_.parameters = Parameter::read(data_.get(kParameters), where_);
      check_names();
      std::optional<std::filesystem::path> battle =
         options.battle ? options.battle : world_ ? world_->battle() : std::nullopt;

      if (battle)
      {
         battle_ = told_as(where_ + ": ", [&] { return Species(real_path(*battle), options.sources); });
      }

      reader_.emplace(battle_ ? &*battle_ : nullptr, made_.areas, options.page);
   }

   Compiler(const Compiler&) = delete;
   Compiler& operator=(const Compiler&) = delete;

   Compiled run()
   {
      for (const Entry& entry : made_.entries)
      {
         made_.species.push_back(
            entry.species ? reader_->species(*entry.species,
                                             message(where_, ": entry ", json::repr(entry.key), " species"))
                          : kNoValue);
      }

      read_values();
      read_habitat();

      if (const Function* reveal = function(kReveal))
      {
         made_.reveal = Reveal::read(*reveal, made_.functions, made_.parameters, where_);
      }

      read_held_items();

      if (const Function* research = function(kResearch))
      {
         std::optional<std::vector<std::string>> moves = move_names();
         made_.research =
            Research::read(*research, made_.parameters, made_.entries, moves ? &*moves : nullptr, where_);
      }

      if (world_)
      {
         made_.places = world_->places(made_.areas, made_.dexes, made_.habitat ? &*made_.habitat : nullptr, where_);
      }

      made_.species_names = battle_ ? battle_->names() : std::vector<std::string>();
      return std::move(made_);
   }

private:
   const Function* function(const std::string& kind) const
   {
      return function_of(made_.functions, kind);
   }

   void check_names() const
   {
      std::vector<std::string> parameters = mapped(made_.parameters, &Parameter::name);
      std::vector<std::string> both =
         kept(mapped(made_.functions, &Function::name),
              [&](const std::string& name) { return contains(parameters, name); });

      if (!both.empty())
      {
         std::ranges::sort(both);
         refuse(where_, ": ", join(both, ", "), " is both a parameter and a function");
      }
   }

   void read_values()
   {
      json::Value stated = data_.get(kValues, json::Object());
      const json::Object* given = stated.object();

      if (given == nullptr)
      {
         refuse(where_, ": values maps entry keys to their values");
      }

      for (const std::string& key : given->keys())
      {
         if (place_of_entry(made_.entries, key) < 0)
         {
            refuse(where_, ": values: unknown entry ", json::repr(key));
         }
      }

      for (const Parameter& parameter : made_.parameters)
      {
         json::Value usual =
            reader_->default_of(parameter, message(where_, ": parameter ", json::repr(parameter.name)));
         made_.values.emplace_back(made_.entries.size(), usual);
      }

      changes_.resize(made_.entries.size());

      for (const auto& [key, value] : *given)
      {
         read_entry(key, value);
      }
   }

   void read_entry(const std::string& key, const json::Value& given)
   {
      std::string here = message(where_, ": entry ", json::repr(key));
      auto entry = static_cast<size_t>(place_of_entry(made_.entries, key));

      if (given.object() == nullptr)
      {
         refuse(here, ": values is an object of parameter values");
      }

      for (const auto& [name, value] : *given.object())
      {
         int place = place_of_first(made_.parameters, [&](const Parameter& one) { return one.name == name; });
         auto one = std::ranges::find(made_.functions, name, &Function::name);
         std::string kind = one != made_.functions.end() ? one->kind : "";

         if (kind == kHabitat)
         {
            changes_[entry] = reader_->read_override(value, message(here, " ", name));
         }
         else if (kind == kHeldItems)
         {
            refuse(here, ": ", json::repr(name), " is the held_items function: its items come from the battle "
                                                 "manifest's species (unowned_items), an entry gives no value for it");
         }
         else if (!kind.empty())
         {
            refuse(here, ": ", json::repr(name), " is a function that takes no per-entry value");
         }
         else if (place < 0)
         {
            refuse_name(name, here);
         }
         else if (at(made_.parameters, place).is_saved)
         {
            refuse(here, ": ", json::repr(name),
                   " is a save parameter: its values come from play (its start is its \"default\")");
         }
         else
         {
            made_.values[static_cast<size_t>(place)][entry] =
               reader_->read(at(made_.parameters, place), value, message(here, " ", name));
         }
      }
   }

   [[noreturn]] void refuse_name(const std::string& name, const std::string& here) const
   {
      std::vector<std::string> functions = mapped(made_.functions, &Function::name);
      std::vector<std::string> known = mapped(made_.parameters, &Parameter::name);
      std::ranges::sort(functions);
      append(known, functions);
      refuse(here, ": unknown parameter ", json::repr(name), " (", listed(known), ")");
   }

   void read_habitat()
   {
      const Function* habitat = function(kHabitat);

      if (habitat == nullptr)
      {
         return;
      }

      if (!world_)
      {
         refuse(where_, ": the ", json::repr(habitat->name),
                " function reads the world's encounter tables, but the project names no world (\"maps\")");
      }

      made_.habitat = Habitat::compute(world_->encounters(), made_.areas, made_.entries, changes_, habitat->tiers,
                                       where_);
      made_.warnings = mapped(made_.habitat->unplaced, [&](const std::string& map)
      {
         return message(where_, ": warning: map ", json::repr(map),
                        " has encounter tables but is in no area (its species are left out of the habitat)");
      });
   }

   void read_held_items()
   {
      const Function* held = function(kHeldItems);

      if (held == nullptr)
      {
         return;
      }

      if (!battle_)
      {
         refuse(where_, ": the ", json::repr(held->name), " function reads the battle manifest's species, but the "
                                                          "project names no battle manifest (\"battle\")");
      }

      made_.held_items = told_as(message(where_, ": ", json::repr(held->name), ": "),
                                 [&] { return HeldItems::read(*battle_, made_.entries, where_); });
   }

   /// The battle's moves, or nothing without a battle.
   std::optional<std::vector<std::string>> move_names() const
   {
      if (!battle_)
      {
         return std::nullopt;
      }

      return mapped(battle_->battle().objects("moves"),
                    [](const json::Object* move) { return json::words(move->get(kName)); });
   }

   const Options& options_;
   std::string where_;
   json::Object data_;
   std::optional<WorldReader> world_;
   std::optional<Species> battle_;
   std::optional<ValueReader> reader_;
   std::vector<std::optional<HabitatOverride>> changes_;
   Compiled made_;
};

} // namespace

int64_t Compiled::save_bytes() const
{
   int64_t bytes = 0;

   for (const Parameter& parameter : parameters)
   {
      bytes += parameter.is_saved ? parameter.bytes : 0;
   }

   return bytes * count_of(entries);
}

int Compiled::position(const std::string& key) const
{
   int place = place_of_entry(entries, key);

   if (place < 0)
   {
      throw DocumentError(message("no entry ", json::repr(key)));
   }

   return place;
}

Compiled compile(const std::filesystem::path& path, const Options& options)
{
   return Compiler(real_path(path), options).run();
}

json::Object load(const std::filesystem::path& path, const ManifestSources& sources)
{
   std::string where = path.filename().string();
   json::Value read = sources.load(path, where);

   if (json::Object* given = read.edit_object())
   {
      given->remove(kExtensionKey);
      json::Array* areas = given->edit_array(kAreas);

      for (size_t i = 0; areas != nullptr && i < areas->size(); i++)
      {
         if (json::Object* area = areas->edit(i).edit_object())
         {
            area->remove(kExtensionKey);
         }
      }
   }

   const json::Object& data = check_keys(read, "file", where);

   if (!data.get("schema").is(kSchema))
   {
      refuse(where, ": schema must be '", kSchema, "'");
   }

   return data;
}

} // namespace jasper::bestiaries
