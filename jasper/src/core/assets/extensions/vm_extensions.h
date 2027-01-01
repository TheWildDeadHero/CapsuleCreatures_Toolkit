/// @file
/// A game's own commands of the engine's virtual machines, with their uses and sizes.
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/extensions/vm_manifest.h"
#include "compilers/extensions/vm_usage.h"

namespace jasper
{

/// A command with what is known about it.
struct VmRow
{
   std::string table;      ///< The key of the table it is in.
   std::string manifest;   ///< The name of the manifest that declares it.
   VmOp op;
   std::optional<int64_t> uses;          ///< How often the banks use it; nothing when no record says so.
   std::optional<int64_t> bytes;         ///< A native's bytes on the device.
   std::optional<int64_t> owner_bytes;   ///< The bytes of the package a script's native is in.
   std::optional<bool> is_implemented;   ///< Whether the game has a script's native; nothing for others.
   std::string milestone;                ///< When a script's native is due.

   /// What the command is, a line each.
   std::vector<std::string> lines() const;
};

/// What a table of commands comes to.
struct VmSummary
{
   std::string table;
   int ops = 0;
   int generic = 0;
   int aliases = 0;
   int natives = 0;
   int proven = 0;              ///< Natives that could be aliases.
   std::optional<int> unused;   ///< Commands no bank uses; nothing when no record says so.

   int alias_percent() const;
};

/// The natives of scripts that are natives for the same reason.
struct VmNativeClass
{
   std::string label;
   int natives = 0;
   int64_t uses = 0;
};

class VmExtensions
{
public:
   /// A name for commands to show, and their kinds.
   using Filter = std::pair<std::string, std::vector<std::string>>;

   /// The files an extension is read from.
   struct Files
   {
      std::vector<std::string> manifests;
      std::vector<std::string> usage;
      std::string sizes = {};   ///< A listing of a build, or empty.
   };

   /// The file with a game's script natives.
   static constexpr const char* kNativesFile = "natives_vm_ext.json";

   /// What the list can be limited to.
   static const std::vector<Filter>& filters();

   /// The engine's sample of a battle machine's commands.
   static Files sample(const std::string& engine);

   /// The engine's script commands with its sample of natives.
   static Files script_sample(const std::string& engine);

   /// A game's script natives in its folders, with the engine's script commands.
   static Files of_game(const std::string& engine, const std::vector<std::string>& folders);

   /// Why a native is one, in a word.
   static std::string class_of(const std::string& reason);

   /// Reads manifests, records of uses and a listing of a build; throws DocumentError when one can't be read.
   explicit VmExtensions(const Files& files);

   const std::vector<VmRow>& rows() const;

   /// What is wrong with the commands, and what could be better.
   ///@{
   const std::vector<std::string>& errors() const;
   const std::vector<std::string>& warnings() const;
   ///@}

   /// The tables they are in.
   std::vector<std::string> tables() const;

   std::vector<VmSummary> summary() const;

   /// The script natives by why they are natives.
   std::vector<VmNativeClass> native_classes() const;

   /// The commands that fit.
   /// @param table  their table, or empty for every one
   /// @param text   a part of the name or reason
   std::vector<const VmRow*> filtered(const std::string& table, const std::vector<std::string>& kinds,
                                      const std::string& text) const;

   /// The natives with their reasons, owners and sizes.
   std::string report() const;

private:
   void read(const Files& files);

   std::vector<VmRow> rows_;
   std::vector<std::string> errors_;
   std::vector<std::string> warnings_;
   vm_usage::Uses uses_;
};

} // namespace jasper
