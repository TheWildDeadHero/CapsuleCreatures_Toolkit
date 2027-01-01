/// @file
/// See vm_usage.h.
#include "compilers/extensions/vm_usage.h"

#include <algorithm>

#include "compilers/manifests.h"
#include "files.h"
#include "json/json_text.h"

namespace jasper::vm_usage
{

namespace
{

using manifests::refuse;
using vm_manifest::part;

constexpr const char* kSchema = "capsule.vm-usage/1";
constexpr const char* kScriptSchema = "capsule.usage/1";
constexpr std::string_view kAnonymous = "(anonymous namespace)";
constexpr std::string_view kScope = "::";

/// Where a script record counts the commands of a table.
struct ScriptTable
{
   const char* category;
   const char* key;
};

constexpr ScriptTable kScriptTables[] = {{"script.op", "script"}, {"script.native", "script:native"}};

/// Uses while files are read; the order of the tables is kept beside them.
class Counter
{
public:
   void add(const std::string& key, const json::Object& ops, const std::string& file)
   {
      if (!contains(keys_, key))
      {
         keys_.push_back(key);
      }

      for (const auto& [name, count] : ops)
      {
         if (count.integer() == nullptr)
         {
            refuse(file, ": ", name, ": ", json::repr(count), " is no count");
         }

         counts_[key][name] += *count.integer();
      }
   }

   Uses uses()
   {
      Uses made;

      for (const std::string& key : keys_)
      {
         made.add(key, std::move(counts_[key]));
      }

      return made;
   }

private:
   std::vector<std::string> keys_;
   std::map<std::string, std::map<std::string, int64_t>> counts_;
};

/// A text without every copy of a part.
std::string without(std::string text, std::string_view part)
{
   for (size_t at = text.find(part); at != std::string::npos; at = text.find(part, at))
   {
      text.erase(at, part.size());
   }

   return text;
}

/// A function's name without its parameters, cut at its last "::".
std::pair<std::string, std::string> scope_and_name(const std::string& name, std::string_view anonymous)
{
   std::string plain = split_once(without(name, anonymous), '(').first;
   size_t at = plain.rfind(kScope);
   return at == std::string::npos ? std::pair(std::string(), plain)
                                  : std::pair(plain.substr(0, at), plain.substr(at + kScope.size()));
}

} // namespace

Uses read(const std::vector<std::string>& paths)
{
   Counter counter;

   for (const std::string& path : paths)
   {
      json::Object raw = json::load(path);
      std::string file = std::filesystem::path(path).filename().string();

      if (raw.get("schema").is(kScriptSchema))
      {
         json::Object used = part(raw, "used", file);

         for (const ScriptTable& table : kScriptTables)
         {
            counter.add(table.key, part(used, table.category, file), file);
         }
      }
      else if (raw.get("schema").is(kSchema))
      {
         const json::Value& vm = raw.get("vm");

         if (!raw.contains("vm") || vm.array() != nullptr || vm.object() != nullptr)
         {
            refuse("'vm'");
         }

         std::string table = json::words(raw.get("table", VmManifest::kMainTable));
         counter.add(vm_manifest::key_of(json::words(vm), table), part(raw, "ops", file), file);
      }
      else
      {
         refuse(file, ": schema must be ", kSchema, " or ", kScriptSchema);
      }
   }

   return counter.uses();
}

std::vector<Function> functions(const std::string& listing)
{
   constexpr size_t kFields = 3;   // address, size and type; the name is the rest of the line
   constexpr size_t kSize = 1;
   constexpr size_t kType = 2;
   constexpr int kHexBase = 16;
   constexpr const char* kBlanks = " \t";
   std::vector<Function> made;

   for (const std::string& line : lines_of(read_text_file(listing)))
   {
      std::vector<std::string> parts;
      size_t at = line.find_first_not_of(kBlanks);

      while (at != std::string::npos && parts.size() < kFields)
      {
         size_t end = line.find_first_of(kBlanks, at);
         parts.push_back(line.substr(at, end - at));
         at = line.find_first_not_of(kBlanks, end);
      }

      if (at == std::string::npos || !contains({"t", "T", "w", "W"}, parts[kType]))
      {
         continue;
      }

      std::optional<int64_t> bytes = whole_number(parts[kSize], kHexBase);

      if (!bytes)
      {
         refuse("invalid literal for int() with base 16: ", json::repr(parts[kSize]));
      }

      made.push_back({line.substr(at), *bytes});
   }

   return made;
}

Sizes by_name(const std::vector<Function>& functions)
{
   Sizes sizes;

   for (const Function& one : functions)
   {
      std::string name = scope_and_name(one.name, kAnonymous).second;
      sizes[split_once(name, '.').first] += one.bytes;
   }

   return sizes;
}

Sizes by_namespace(const std::vector<Function>& functions)
{
   Sizes sizes;

   for (const Function& one : functions)
   {
      sizes[scope_and_name(one.name, message(kAnonymous, kScope)).first] += one.bytes;
   }

   return sizes;
}

std::optional<int64_t> of_owner(const VmManifest& manifest, const std::string& owner, const Sizes& namespaces)
{
   const json::Object* owners = manifest.dispatch.child("owners");
   json::Value named = owners != nullptr ? owners->get(owner) : json::Value();
   std::vector<std::string> roots;

   if (named.array() != nullptr)
   {
      roots = named.array()->texts();
   }
   else if (named.text() != nullptr && !named.text()->empty())
   {
      roots = {*named.text()};
   }

   if (roots.empty())
   {
      return std::nullopt;
   }

   int64_t bytes = 0;

   for (const auto& [name, size] : namespaces)
   {
      auto holds = [&name = name](const std::string& root)
      {
         return name == root || name.starts_with(message(root, kScope));
      };
      bytes += std::ranges::any_of(roots, holds) ? size : 0;
   }

   return bytes;
}

} // namespace jasper::vm_usage
