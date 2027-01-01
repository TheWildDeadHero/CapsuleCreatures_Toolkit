/// @file
/// A game's commands for one table of a virtual machine of the engine (capsule.vm-ext/1; the engine's tools/vm_ext.py).
#pragma once

#include <cstdint>
#include <filesystem>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper
{

/// An operand of a command.
struct VmOperand
{
   std::string name;
   std::string type;
   std::optional<int> at;   ///< The byte it starts at; nothing behind a list of any length.
};

/// A command of a virtual machine.
struct VmOp
{
   /// @name What a command is
   ///@{
   static constexpr const char* kGeneric = "generic";   ///< The engine's own.
   static constexpr const char* kAlias = "alias";       ///< Made of the engine's steps.
   static constexpr const char* kNative = "native";     ///< A function of the game.
   ///@}

   int id = 0;   ///< The number in the bytecode.
   std::string name;
   std::string kind;
   std::vector<VmOperand> operands;
   std::optional<int> size;         ///< The command's bytes; nothing when they vary.
   std::string symbol;              ///< A native's C++ function.
   std::string reason;              ///< Why a native is no alias.
   std::vector<json::Object> steps; ///< What an alias runs, or a native could.
   bool waits = false;
   std::string owner;
   int64_t tier = 0;
   std::vector<std::string> glitch;
   bool overrides = false;          ///< Whether it replaces a generic command.
   std::string parity;              ///< Whether a native's possible alias is proven.
   bool is_implemented = true;      ///< Whether the game has the native.
   json::Object raw;                ///< The command as it is written.
};

/// What a native's alias has to be to replace it.
inline constexpr const char* kProvenParity = "proven";

/// A manifest of commands.
struct VmManifest
{
   /// @name The names of machines and tables with rules of their own
   ///@{
   static constexpr const char* kNativeTable = "native";
   static constexpr const char* kMainTable = "main";
   static constexpr const char* kScript = "script";
   static constexpr const char* kAnim = "anim";
   static constexpr const char* kBattle = "battle";
   ///@}

   std::filesystem::path path;
   std::string vm;
   std::string table;
   std::string name;
   int64_t first = 0;                       ///< The lowest number its commands may have.
   int64_t last = 0;                        ///< The highest one.
   std::map<int, VmOp> ops;
   std::vector<VmOp> sub_ops;               ///< Natives chosen by an operand of a command.
   std::set<std::string, std::less<>> refs; ///< The names of the references steps may use.
   json::Object dispatch;                   ///< How the commands are run.

   std::string file() const;

   /// The name of its table among those of every machine.
   std::string key() const;

   /// Whether it holds the natives of scripts.
   bool has_script_natives() const;
};

namespace vm_manifest
{

/// The name of a table among those of every machine.
std::string key_of(const std::string& vm, const std::string& table);

/// Reads manifests that are used together; throws ManifestError when one is wrong or two want the same numbers.
std::vector<VmManifest> read_all(const std::vector<std::string>& paths);

/// A command's number as it is shown.
std::string shown(int64_t id);

/// Refuses an object that is no reference.
void check_ref(const json::Object& given);

/// An object of a manifest, empty when it is not stated.
json::Object part(const json::Object& from, std::string_view key, const std::string& where);

/// Texts of a manifest, none when they are not stated.
std::vector<std::string> texts(const json::Object& from, std::string_view key, const std::string& where);

} // namespace vm_manifest

} // namespace jasper
