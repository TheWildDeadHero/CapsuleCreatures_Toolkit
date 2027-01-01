/// @file
/// See vm_checks.h.
#include "compilers/extensions/vm_checks.h"

#include <iterator>
#include <regex>

#include "files.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper::vm_checks
{

namespace
{

using vm_manifest::shown;

/// The commands of the animation machine itself.
constexpr const char* kAnimOps[] = {
   "end", "delay", "wait_visual", "wait_sound", "jump", "call", "return", "set_arg", "jump_if_arg_eq",
   "create_sprite", "create_task", "create_sound_task", "load_gfx", "unload_gfx", "play_se", "set_blend",
   "blend_off", "bg_show", "bg_scroll", "nop",
};

/// Calls a function with every match of an expression in a text.
template <typename Found>
void each_match(const std::string& text, const std::regex& expression, Found found)
{
   for (std::sregex_iterator match(text.begin(), text.end(), expression), end; match != end; ++match)
   {
      found(*match);
   }
}

void check_banks(const std::vector<VmManifest>& manifests, const vm_usage::Uses& uses, Problems& problems)
{
   for (const auto& [key, ops] : uses)
   {
      std::map<int, std::string> by_id;

      for (const VmManifest& manifest : manifests)
      {
         if (manifest.key() == key)
         {
            for (const auto& [id, op] : manifest.ops)
            {
               by_id[id] = op.name;
            }
         }
      }

      std::set<std::string> names;

      for (const auto& [id, name] : by_id)
      {
         names.insert(name);
      }

      if (key == VmManifest::kAnim)
      {
         names.insert(std::begin(kAnimOps), std::end(kAnimOps));
      }

      for (const auto& [name, count] : ops)
      {
         if (!names.contains(name))
         {
            problems.errors.push_back(message("usage: ", key, " op ", json::repr(name),
                                              " is emitted by a bank but not declared"));
         }
      }
   }
}

/// The functions with a prefix that run a command of a machine, with the file each is in.
std::map<std::string, std::string> functions(const std::vector<std::filesystem::path>& files,
                                             const std::string& prefix, const std::string& vm)
{
   static const std::regex kSpecial(R"([.^$|()\[\]{}*+?\\])");
   std::string parameter = vm == VmManifest::kAnim ? "Player" : "Machine";
   std::regex expression(message(R"(^\s*(?:static\s+)?void\s+()", std::regex_replace(prefix, kSpecial, R"(\$&)"),
                                 R"(\w*)\s*\(\s*(?:\[\[\w+\]\]\s*)?(?:[\w:]*::)?)", parameter, R"(\s*&[^;\n]*$)"),
                         std::regex::ECMAScript | std::regex::multiline);
   std::map<std::string, std::string> found;

   for (const std::filesystem::path& file : files)
   {
      each_match(read_text_file(file), expression,
                 [&](const std::smatch& match) { found.try_emplace(match.str(1), file.filename().string()); });
   }

   return found;
}

void check_commands(const VmManifest& manifest, const std::vector<std::filesystem::path>& files, Problems& problems)
{
   std::string prefix = json::words(manifest.dispatch.get("native_prefix", ""));
   std::map<std::string, std::string> defined = functions(files, prefix, manifest.vm);
   std::set<std::string> known;

   for (const auto& [id, op] : manifest.ops)
   {
      if (op.kind == VmOp::kNative)
      {
         known.insert(op.symbol);

         if (!defined.contains(op.symbol))
         {
            problems.errors.push_back(message(manifest.file(), ": native ", op.name, " (", shown(id), "): ",
                                              op.symbol, " is not defined in the sources"));
         }
      }
   }

   for (const VmOp& op : manifest.sub_ops)
   {
      if (op.kind == VmOp::kNative)
      {
         known.insert(op.symbol);
      }
   }

   for (const std::string& helper : vm_manifest::texts(manifest.dispatch, "helpers", manifest.file()))
   {
      known.insert(helper);
   }

   for (const auto& [name, file] : defined)
   {
      if (!prefix.empty() && !known.contains(name))
      {
         problems.errors.push_back(message(manifest.file(), ": ", name, " (", file, ") has no manifest entry"));
      }
   }
}

void check_script_natives(const VmManifest& manifest, const std::vector<std::filesystem::path>& files,
                          Problems& problems)
{
   static const std::regex kIds(R"(\bNATIVE_\w+)");
   static const std::regex kWords(R"re("(\w+)")re");
   std::set<std::string> found;

   for (const std::filesystem::path& file : files)
   {
      std::string text = read_text_file(file);
      each_match(text, kIds, [&](const std::smatch& match) { found.insert(match.str()); });
      each_match(text, kWords, [&](const std::smatch& match) { found.insert(match.str(1)); });
   }

   for (const auto& [id, op] : manifest.ops)
   {
      bool is_named = found.contains(op.symbol) || found.contains(message("NATIVE_", capitals(op.symbol)));
      std::string called = message(manifest.file(), ": native ", op.name, " (", id, ")");

      if (op.is_implemented && !is_named)
      {
         problems.errors.push_back(message(called, " is marked implemented, but no source refers to it"));
      }
      else if (is_named && !op.is_implemented)
      {
         problems.errors.push_back(message(called, " is referenced in the sources, but marked not implemented"));
      }
   }
}

void check_sources(const VmManifest& manifest, Problems& problems)
{
   std::vector<std::filesystem::path> files;

   for (const std::string& name : vm_manifest::texts(manifest.dispatch, "sources", manifest.file()))
   {
      files.push_back(manifest.path.parent_path() / name);
   }

   if (!files.empty())
   {
      auto check = manifest.has_script_natives() ? check_script_natives : check_commands;
      check(manifest, files, problems);
   }
}

} // namespace

Problems of(const std::vector<VmManifest>& manifests, const vm_usage::Uses& uses)
{
   Problems problems;

   for (const VmManifest& manifest : manifests)
   {
      check_sources(manifest, problems);

      for (const auto& [id, op] : manifest.ops)
      {
         if (op.kind == VmOp::kNative && op.parity == kProvenParity)
         {
            problems.warnings.push_back(message(manifest.file(), ": native ", op.name, " (", shown(id), ") matches ",
                                                "its proven alias candidate: make it an alias and remove the native"));
         }
      }
   }

   check_banks(manifests, uses, problems);
   return problems;
}

} // namespace jasper::vm_checks
