/// @file
/// The engine's field script machine: its commands, the words of their kinds and its constants. They come from the
/// engine's src/script/script_vm.json, so the editor always knows the language of the engine it works with.
#pragma once

#include <filesystem>
#include <map>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper
{

class ScriptMachine
{
public:
   /// Where the table lies in an engine checkout.
   static constexpr const char* kManifest = "src/script/script_vm.json";

   explicit ScriptMachine(const json::Object& manifest);

   /// The table of an engine checkout.
   static ScriptMachine of_engine(const std::filesystem::path& folder);

   /// The commands' names, by number.
   const std::vector<std::string>& operations() const;

   /// Whether the engine has a command.
   bool has(const std::string& operation) const;

   /// A command's number; throws ManifestError when the engine has no such command.
   int number(const std::string& operation) const;

   /// The words of a kind, in the order of their values. A kind this engine lacks has none.
   std::vector<std::string> words(const std::string& kind) const;

   /// The words of a kind with one more value of each.
   std::map<std::string, json::Value> values(const std::string& kind, const std::string& key) const;

   /// A constant's value (0 for one this engine lacks).
   int constant(const std::string& name) const;

private:
   std::vector<std::string> operations_;
   std::map<std::string, int> numbers_;
   std::map<std::string, std::vector<json::Object>> kinds_;
   std::map<std::string, int> constants_;
};

} // namespace jasper
