/// @file
/// See vm_extensions.h.
#include "assets/extensions/vm_extensions.h"

#include <algorithm>

#include "compilers/extensions/vm_checks.h"
#include "compilers/extensions/vm_steps.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kScriptMachine = "src/script/script_vm.json";
constexpr const char* kSandbox = "apps/sandbox_battle_vm/data/sandbox_vm_ext.json";
constexpr const char* kSamples = "tests/data/vm_ext";
constexpr const char* kUsageFile = "scripts_usage.json";
constexpr const char* kNotImplemented = "Not implemented";
constexpr const char* kOther = "Other";

/// A class of natives, by how their reasons start.
struct ReasonClass
{
   const char* start;
   const char* label;
};

constexpr ReasonClass kClasses[] = {
   {"game-specific", "Game-specific rules"}, {"implemented natively", "Implemented, not converted"},
   {"waits for", "Waiting for a feature"},   {"stand-in", "Stand-ins"},
   {"not implemented", kNotImplemented},     {"unclassified", "Unclassified"},
};

/// The first file with a name in a folder or those inside it, the folders in order.
std::vector<std::string> first(const std::vector<std::string>& folders, const std::string& file)
{
   for (const std::string& folder : folders)
   {
      std::vector<std::string> found;
      std::error_code problem;
      using Walk = std::filesystem::recursive_directory_iterator;

      for (Walk entry(folder, std::filesystem::directory_options::skip_permission_denied, problem), end;
           !problem && entry != end; entry.increment(problem))
      {
         if (entry->path().filename() == file)
         {
            found.push_back(entry->path().string());
         }
      }

      if (!found.empty())
      {
         return {std::ranges::min(found)};
      }
   }

   return {};
}

VmRow make_row(const VmManifest& manifest, const VmOp& op, const vm_usage::Uses& uses, const vm_usage::Sizes& own,
               const vm_usage::Sizes& spaces)
{
   VmRow row;
   row.table = manifest.key();
   row.manifest = manifest.name;
   row.op = op;

   if (const auto* counts = uses.find(row.table))
   {
      auto count = counts->find(op.name);
      row.uses = count != counts->end() ? count->second : 0;
   }

   if (!manifest.has_script_natives())
   {
      if (auto bytes = own.find(op.symbol); op.kind == VmOp::kNative && bytes != own.end())
      {
         row.bytes = bytes->second;
      }

      return row;
   }

   const json::Value& milestone = op.raw.get("milestone");
   row.is_implemented = op.is_implemented;
   row.milestone = milestone.is_truthy() ? json::words(milestone) : "";

   if (const int64_t* stated = op.raw.get("uses").integer(); stated != nullptr && !row.uses)
   {
      row.uses = *stated;
   }

   if (!spaces.empty())
   {
      row.owner_bytes = vm_usage::of_owner(manifest, op.owner, spaces);
   }

   return row;
}

std::string label_of(const VmRow& row)
{
   std::string label = VmExtensions::class_of(row.op.reason);
   return label == kNotImplemented && !row.milestone.empty() ? message(label, " (", row.milestone, ")") : label;
}

/// A class's place in the order they are listed in.
size_t place_of(const std::string& label)
{
   auto is_it = [&](const ReasonClass& one)
   {
      return label == one.label || label.starts_with(message(one.label, " ("));
   };
   return static_cast<size_t>(std::ranges::find_if(kClasses, is_it) - std::begin(kClasses));
}

} // namespace

std::vector<std::string> VmRow::lines() const
{
   constexpr const char* kNone = "-";
   auto or_none = [](const std::string& text) { return text.empty() ? kNone : text; };
   std::vector<std::string> operands;
   std::vector<std::string> steps;

   for (const VmOperand& one : op.operands)
   {
      operands.push_back(message(one.name, ": ", one.type));
   }

   for (const json::Object& step : op.steps)
   {
      steps.push_back(message("   ", vm_steps::text_of(step)));
   }

   std::vector<std::string> made = {
      message(op.name, " (", vm_manifest::shown(op.id), ") in ", table, " \u2014 ", op.kind, ", ", manifest),
      message("Owner ", or_none(op.owner), ", tier ", op.tier, op.waits ? ", may wait" : ""),
      message("Operands: ", operands.empty() ? "none" : join(operands, ", ")),
   };
   bool is_native = op.kind == VmOp::kNative;

   if (is_native)
   {
      made.push_back(message("Native: ", op.symbol));
      made.push_back(message("Reason: ", op.reason));
   }

   if (is_native && is_implemented)
   {
      made.push_back(message("Implemented by the game: ", *is_implemented ? "yes" : "no (its generic stand-in)"));
      made.push_back(message("Milestone: ", or_none(milestone), ", class: ", VmExtensions::class_of(op.reason)));
      made.push_back(message("Owner's GBA bytes: ", owner_bytes ? to_text(*owner_bytes) : kNone));
   }

   if (!is_native || !steps.empty())
   {
      made.push_back(is_native ? message("Alias candidate (", op.parity, "):") : "Steps:");
      std::ranges::move(steps, std::back_inserter(made));
   }

   if (!op.glitch.empty())
   {
      made.push_back(message("Glitch hooks: ", join(op.glitch, ", ")));
   }

   return made;
}

int VmSummary::alias_percent() const
{
   constexpr int kPercent = 100;
   return ops > 0 ? aliases * kPercent / ops : 0;
}

const std::vector<VmExtensions::Filter>& VmExtensions::filters()
{
   static const std::vector<Filter> kFilters = {
      {"All ops", {VmOp::kGeneric, VmOp::kAlias, VmOp::kNative}},
      {"Natives", {VmOp::kNative}},
      {"Aliases", {VmOp::kAlias}},
      {"Generic ops", {VmOp::kGeneric}},
   };
   return kFilters;
}

VmExtensions::Files VmExtensions::sample(const std::string& engine)
{
   return {{(std::filesystem::path(engine) / kSandbox).string()}, {}};
}

VmExtensions::Files VmExtensions::script_sample(const std::string& engine)
{
   std::filesystem::path root(engine);
   std::filesystem::path from = root / kSamples;
   return {{(root / kScriptMachine).string(), (from / "script_natives_vm_ext.json").string()},
           {(from / "script_usage.json").string()}};
}

VmExtensions::Files VmExtensions::of_game(const std::string& engine, const std::vector<std::string>& folders)
{
   Files files = {{(std::filesystem::path(engine) / kScriptMachine).string()}, first(folders, kUsageFile)};
   std::ranges::copy(first(folders, kNativesFile), std::back_inserter(files.manifests));
   return files;
}

std::string VmExtensions::class_of(const std::string& reason)
{
   auto found = std::ranges::find_if(kClasses, [&](const ReasonClass& one) { return reason.starts_with(one.start); });
   return found != std::end(kClasses) ? found->label : kOther;
}

VmExtensions::VmExtensions(const Files& files)
{
   try
   {
      read(files);
   }
   catch (const StudioError& error)
   {
      throw DocumentError(error.what());
   }
}

void VmExtensions::read(const Files& files)
{
   std::vector<VmManifest> manifests = vm_manifest::read_all(files.manifests);
   uses_ = vm_usage::read(files.usage);
   auto functions = files.sizes.empty() ? std::vector<vm_usage::Function>() : vm_usage::functions(files.sizes);
   vm_checks::Problems problems = vm_checks::of(manifests, uses_);
   errors_ = std::move(problems.errors);
   warnings_ = std::move(problems.warnings);
   vm_usage::Sizes own = vm_usage::by_name(functions);
   vm_usage::Sizes spaces = vm_usage::by_namespace(functions);

   for (const VmManifest& manifest : manifests)
   {
      for (const auto& [id, op] : manifest.ops)
      {
         rows_.push_back(make_row(manifest, op, uses_, own, spaces));
      }
   }
}

const std::vector<VmRow>& VmExtensions::rows() const
{
   return rows_;
}

const std::vector<std::string>& VmExtensions::errors() const
{
   return errors_;
}

const std::vector<std::string>& VmExtensions::warnings() const
{
   return warnings_;
}

std::vector<std::string> VmExtensions::tables() const
{
   std::vector<std::string> keys;

   for (const VmRow& row : rows_)
   {
      keys.push_back(row.table);
   }

   return distinct(keys);
}

std::vector<VmSummary> VmExtensions::summary() const
{
   std::vector<VmSummary> made;

   for (const std::string& table : tables())
   {
      VmSummary one;
      one.table = table;
      one.unused = uses_.contains(table) ? std::optional(0) : std::nullopt;

      for (const VmRow& row : rows_)
      {
         if (row.table != table)
         {
            continue;
         }

         bool is_native = row.op.kind == VmOp::kNative;
         one.ops++;
         one.generic += row.op.kind == VmOp::kGeneric ? 1 : 0;
         one.aliases += row.op.kind == VmOp::kAlias ? 1 : 0;
         one.natives += is_native ? 1 : 0;
         one.proven += is_native && row.op.parity == kProvenParity ? 1 : 0;

         if (one.unused && row.uses == 0)
         {
            ++*one.unused;
         }
      }

      made.push_back(std::move(one));
   }

   return made;
}

std::vector<VmNativeClass> VmExtensions::native_classes() const
{
   std::vector<VmNativeClass> made;

   for (const VmRow& row : rows_)
   {
      if (row.op.kind != VmOp::kNative || !row.is_implemented)
      {
         continue;
      }

      std::string label = label_of(row);
      auto found = std::ranges::find(made, label, &VmNativeClass::label);

      if (found == made.end())
      {
         made.push_back({label});
         found = std::prev(made.end());
      }

      found->natives++;
      found->uses += row.uses.value_or(0);
   }

   std::ranges::stable_sort(made, {},
                            [](const VmNativeClass& one) { return std::pair(place_of(one.label), one.label); });
   return made;
}

std::vector<const VmRow*> VmExtensions::filtered(const std::string& table, const std::vector<std::string>& kinds,
                                                 const std::string& text) const
{
   std::string wanted = lowered(text);
   auto has_text = [&](const std::string& in) { return lowered(in).find(wanted) != std::string::npos; };
   std::vector<const VmRow*> found;

   for (const VmRow& row : rows_)
   {
      if ((table.empty() || row.table == table) && contains(kinds, row.op.kind) &&
          (has_text(row.op.name) || has_text(row.op.reason)))
      {
         found.push_back(&row);
      }
   }

   return found;
}

std::string VmExtensions::report() const
{
   std::string text;

   for (const VmSummary& one : summary())
   {
      text += message(one.table, ": ", one.ops, " ops, ");
      text += one.generic > 0 ? message(one.generic, " generic, ") : "";
      text += message(one.aliases, " aliases (", one.alias_percent(), "%), ", one.natives, " natives");
      text += one.unused ? message(", ", *one.unused, " unused\n") : "\n";
   }

   for (const VmNativeClass& one : native_classes())
   {
      text += message(one.label, ": ", one.natives, " natives, ", one.uses, " uses\n");
   }

   for (const VmRow& one : rows_)
   {
      if (one.op.kind == VmOp::kNative)
      {
         std::optional<int64_t> bytes = one.bytes ? one.bytes : one.owner_bytes;
         text += message(one.table, "\t", vm_manifest::shown(one.op.id), "\t", one.op.name, "\t", one.op.owner, "\t",
                         bytes ? message(*bytes, " B") : "-", "\t", one.op.reason, "\n");
      }
   }

   return text.empty() ? "\n" : text;
}

} // namespace jasper
