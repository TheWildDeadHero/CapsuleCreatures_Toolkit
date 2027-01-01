/// @file
/// See save_shapes.h.
#include "scripts/save_shapes.h"

#include <algorithm>
#include <map>
#include <set>

#include "collections.h"
#include "compilers/battles/checks.h"
#include "errors.h"
#include "files.h"
#include "hashes.h"
#include "json/json_text.h"
#include "scripts/script_compiler.h"
#include "scripts/script_surroundings.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kFormat = "capsule.save_history/1";
constexpr const char* kFormatKey = "format";
constexpr const char* kShapes = "shapes";
constexpr const char* kBank = "bank";
constexpr const char* kBytes = "bytes";
constexpr const char* kEntries = "entries";
constexpr int kNamePlaceholder = 0;     ///< The kind of placeholders that have a slot for a name.
constexpr size_t kFieldsOfVariable = 4;
constexpr size_t kFieldsWithRange = 6;
constexpr json::Layout kLayout = {1, true};

/// @name The manifest's key of the history, and the file when it names none
///@{
constexpr const char* kHistoryKey = "save_history";
constexpr const char* kHistoryFile = "save_history.json";
///@}

const std::vector<std::string>& lifetimes()
{
   static const std::vector<std::string> kLifetimes = {"permanent", "daily", "area", "map"};
   return kLifetimes;
}

/// The names of all banks, in their order.
std::vector<std::string> banks()
{
   std::vector<std::string> made;

   for (const char* kind : {save_shapes::kFlags, save_shapes::kVariables})
   {
      append(made, mapped(lifetimes(), [&](const std::string& life) { return message(kind, ".", life); }));
   }

   made.push_back(save_shapes::kNames);
   return made;
}

std::string entry_text(const json::Value& entry)
{
   return entry.array() != nullptr ? join(mapped(*entry.array(), battles::shown), ":") : battles::shown(entry);
}

std::string name_of(const json::Value& entry)
{
   const json::Array* fields = entry.array();
   return battles::shown(fields != nullptr && !fields->empty() ? (*fields)[0] : entry);
}

bool is_among(const std::vector<SaveShape>& shapes, const SaveShape& wanted)
{
   return std::ranges::any_of(shapes, [&](const SaveShape& one) { return one.is_same(wanted); });
}

json::Array entry_of(const ScriptBank::Variable& one)
{
   json::Array made = {one.name, one.offset, one.bytes, one.lowest < 0 ? 1 : 0};

   if (save_shapes::usual_range(one.bytes) != std::pair(one.lowest, one.highest))
   {
      made.add(one.lowest);
      made.add(one.highest);
   }

   return made;
}

std::vector<SaveShape> shapes_of(const ScriptCompiler& program)
{
   const ScriptBank& bank = *program.bank();
   std::vector<SaveShape> made;

   for (int i = 0; i < count_of(lifetimes()); i++)
   {
      const std::string& life = at(lifetimes(), i);
      std::vector<std::string> names = kept(bank.flags, [&](const std::string& name)
      {
         return program.flags().at(name).text_or("lifetime", "") == life;
      });
      made.push_back({message(save_shapes::kFlags, ".", life), at(bank.flag_bytes, i), json::Array::of(names)});
   }

   for (int i = 0; i < count_of(lifetimes()); i++)
   {
      std::vector<ScriptBank::Variable> variables =
         kept(bank.variables, [&](const ScriptBank::Variable& one) { return one.lifetime == i; });
      std::ranges::stable_sort(variables, {}, &ScriptBank::Variable::offset);
      json::Array entries;

      for (const ScriptBank::Variable& one : variables)
      {
         entries.add(entry_of(one));
      }

      made.push_back({message(save_shapes::kVariables, ".", at(lifetimes(), i)), at(bank.variable_bytes, i),
                      std::move(entries)});
   }

   json::Array names;

   for (const ScriptBank::Placeholder& one : bank.placeholders)
   {
      if (one.kind == kNamePlaceholder)
      {
         names.add(json::Array{one.name, one.text, one.slot});
      }
   }

   made.push_back({save_shapes::kNames, bank.name_bytes, std::move(names)});
   return made;
}

/// A game's scripts, compiled as they are saved.
class SavedScripts
{
public:
   SavedScripts(const std::filesystem::path& path, const std::filesystem::path& engine)
      : manifest_(loaded(path)), surroundings_(manifest_, path, engine)
   {
      ScriptOutline::Texts sources;

      for (const std::string& source : manifest_.texts("sources"))
      {
         if (is_there(path.parent_path() / source))
         {
            sources[source] = read_text_file(path.parent_path() / source);
         }
      }

      program_ = surroundings_.compile(manifest_, sources);

      if (program_->has_errors() || !program_->bank())
      {
         auto wrong = std::ranges::find_if(program_->diagnostics(), &ScriptDiagnostic::is_error);
         throw DocumentError(message(path.string(), ": the scripts do not compile (",
                                     wrong != program_->diagnostics().end() ? wrong->reason : "", ")"));
      }

      history_file = save_shapes::history_file(manifest_, path.parent_path());
      shapes = shapes_of(*program_);
   }

   const ScriptBank& bank() const
   {
      return *program_->bank();
   }

   std::filesystem::path history_file;
   std::vector<SaveShape> shapes;

private:
   static json::Object loaded(const std::filesystem::path& path)
   {
      try
      {
         return json::load(path);
      }
      catch (const StudioError& error)
      {
         throw DocumentError(error.what());
      }
   }

   json::Object manifest_;
   ScriptSurroundings surroundings_;
   std::unique_ptr<const ScriptCompiler> program_;
};

} // namespace

std::string SaveShape::kind() const
{
   return split_once(bank, '.').first;
}

uint32_t SaveShape::hash() const
{
   std::vector<std::string> parts = {kind()};
   append(parts, mapped(entries, entry_text));
   return entries.empty() ? 0 : hashes::of(join(parts, "\n"));
}

bool SaveShape::is_same(const SaveShape& other) const
{
   return bank == other.bank && hash() == other.hash();
}

namespace save_shapes
{

std::pair<int64_t, int64_t> usual_range(int width)
{
   switch (width)
   {
   case sizeof(uint8_t):
      return {0, UINT8_MAX};
   case sizeof(uint16_t):
      return {0, UINT16_MAX};
   default:
      return {0, INT32_MAX};
   }
}

std::vector<SaveShape> of(const std::filesystem::path& scripts, const std::filesystem::path& engine)
{
   return SavedScripts(scripts, engine).shapes;
}

int record(const std::filesystem::path& scripts, const std::filesystem::path& engine)
{
   SavedScripts saved(scripts, engine);
   std::vector<SaveShape> all = history(saved.history_file);
   std::vector<SaveShape> made = kept(saved.shapes, [&](const SaveShape& one)
   {
      return one.hash() != 0 && !is_among(all, one);
   });

   if (made.empty())
   {
      return 0;
   }

   append(all, made);
   json::Array listed;

   for (const SaveShape& one : all)
   {
      listed.add(json::Object{{kBank, one.bank}, {kBytes, one.bytes}, {kEntries, one.entries}});
   }

   json::Object data = {{kFormatKey, kFormat}, {kShapes, std::move(listed)}};
   write_text_file(saved.history_file, json::format_in(data, kLayout) + "\n");
   return count_of(made);
}

std::vector<std::string> lines(const std::filesystem::path& scripts, const std::filesystem::path& engine)
{
   constexpr size_t kBankWidth = 16;
   SavedScripts saved(scripts, engine);
   std::vector<SaveShape> old = history(saved.history_file);
   std::map<std::string, std::vector<std::string>> names = {
      {kFlags, saved.bank().flags},
      {kVariables, mapped(saved.bank().variables, &ScriptBank::Variable::name)},
      {kNames, mapped(saved.shapes.back().entries, name_of)},
   };
   std::vector<std::string> found;

   for (const SaveShape& one : saved.shapes)
   {
      bool is_known = one.hash() == 0 || is_among(old, one);
      std::string bank = one.bank + std::string(kBankWidth - std::min(kBankWidth, one.bank.size()), ' ');
      found.push_back(message(bank, " ", hex_text(one.hash()), " ", one.bytes, " B ", one.entries.size(), " entries",
                              is_known ? "" : "  (not recorded)"));
   }

   std::set<std::pair<std::string, uint32_t>> seen;

   for (const SaveShape& one : old)
   {
      if (one.hash() == 0 || is_among(saved.shapes, one) || !seen.insert({one.bank, one.hash()}).second)
      {
         continue;
      }

      size_t stay = kept(mapped(one.entries, name_of), [&](const std::string& name)
      {
         return contains(names[one.kind()], name);
      }).size();
      found.push_back(message("recorded ", one.bank, " ", hex_text(one.hash()), ": ", stay, " kept, ",
                              one.entries.size() - stay, " dropped"));
   }

   return found;
}

std::filesystem::path history_file(const json::Object& manifest, const std::filesystem::path& folder)
{
   json::Value name = manifest.get(kHistoryKey, kHistoryFile);

   if (!name.is_null() && name.text() == nullptr)
   {
      throw ScriptError(message(kHistoryKey, " must name the save history file"));
   }

   return folder / json::words(name);
}

std::vector<SaveShape> history(const std::filesystem::path& path)
{
   if (!is_there(path))
   {
      return {};
   }

   json::Value given;

   try
   {
      given = json::parse(read_text_file(path));
   }
   catch (const StudioError& error)
   {
      throw ScriptError(message(path.string(), ": ", error.what()));
   }

   const json::Object* data = given.object();
   const json::Array* listed = data != nullptr ? data->array(kShapes) : nullptr;

   if (listed == nullptr || !data->get(kFormatKey).is(kFormat))
   {
      throw ScriptError(message(path.string(), ": not a ", kFormat, " file"));
   }

   std::vector<SaveShape> found;

   for (size_t i = 0; i < listed->size(); i++)
   {
      const json::Object* one = (*listed)[i].object();
      const json::Array* entries = one != nullptr ? one->array(kEntries) : nullptr;
      std::string where = message(path.string(), ": ", kShapes, "[", i, "]: ");

      if (entries == nullptr || one->text(kBank) == nullptr || !contains(banks(), *one->text(kBank)))
      {
         throw ScriptError(message(where, "a bank (", join(banks(), ", "), ") and its entries"));
      }

      SaveShape shape = {*one->text(kBank), static_cast<int>(one->integer(kBytes, 0)), *entries};

      if (shape.kind() == kVariables && !std::ranges::all_of(*entries, [](const json::Value& entry)
      {
         const json::Array* fields = entry.array();
         return fields != nullptr && (fields->size() == kFieldsOfVariable || fields->size() == kFieldsWithRange);
      }))
      {
         throw ScriptError(where + "variables are [name, offset, width, signed] or [..., lo, hi]");
      }

      found.push_back(std::move(shape));
   }

   return found;
}

} // namespace save_shapes

} // namespace jasper
