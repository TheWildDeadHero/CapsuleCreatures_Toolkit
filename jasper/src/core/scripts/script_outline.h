/// @file
/// The declarations of a game's scripts, with where they are.
#pragma once

#include <array>
#include <functional>
#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "scripts/script_compiler.h"

namespace jasper
{

class ScriptOutline
{
public:
   /// What can be declared, in the outline's order.
   enum class Kind : size_t
   {
      Script,
      Flag,
      Variable,
      Constant,
      Native,
      Map,
      Movement,
      Mart,
      Step,
   };

   /// A kind's word in the sources and its heading.
   struct Heading
   {
      const char* word;
      const char* title;
   };

   static constexpr std::array<Heading, 9> kKinds = {{
      {"script", "Scripts"}, {"flag", "Flags"}, {"var", "Variables"}, {"const", "Constants"}, {"native", "Natives"},
      {"map", "Maps"}, {"movement", "Movements"}, {"mart", "Marts"}, {"step", "Route steps"},
   }};

   struct Item
   {
      std::string name;
      std::string file;     ///< Its source.
      int line;             ///< From 1.
      std::string detail;   ///< Its type, range, parameters or triggers in short.
   };

   /// The sources' texts by their paths.
   using Texts = std::map<std::string, std::string>;

   /// Nothing is declared.
   ScriptOutline() = default;

   /// Reads what a compiler found, also when there are errors.
   /// @param sources  the conditions of triggers are read from them
   ScriptOutline(const ScriptCompiler& made, const Texts& sources);

   /// A kind's declarations, in the order of the sources.
   const std::vector<Item>& items(Kind kind) const;
   std::vector<std::string> names(Kind kind) const;

   /// Where a name is declared, or nothing.
   std::optional<std::pair<Kind, Item>> find(const std::string& name) const;

private:
   using Detail = std::function<std::string(const std::string& name, const ScriptNode& node)>;

   void add(Kind kind, const ScriptCompiler::Declarations& found, const Detail& detail);

   std::array<std::vector<Item>, kKinds.size()> items_;
};

} // namespace jasper
