/// @file
/// A battle's effect sources as syntax trees, with the place of each owner in the text.
#pragma once

#include <cstddef>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "compilers/effects/effect_tree.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper::battle_edits
{

class BattleProject;

/// Where an owner's block stands in its source.
struct OwnerSpan
{
   std::string kind;
   std::string name;
   size_t start;   ///< The place of its first byte.
   size_t end;     ///< The place behind its last byte.
   int line;
};

/// Something wrong with logic.
struct LogicProblem
{
   std::string file;
   int line;
   int column;
   bool is_error;
   std::string message;

   /// The whole line: place, severity and message.
   std::string text() const;
};

/// An effect source that was read. What is read stays until the text changes, so reading again costs nothing.
struct LogicSource
{
   /// An owner of the source.
   struct Owner
   {
      const json::Object* node;
      OwnerSpan span;
   };

   std::string file;              ///< Its path as the battle lists it.
   Document* document;
   std::string text;
   json::Object tree;
   effects::Positions positions;  ///< Where the tree's nodes stand.
   std::vector<Owner> owners;

   /// The text with some owners' blocks replaced, or taken out where there is nothing.
   std::string splice(const std::map<size_t, std::optional<std::string>>& changes) const;

   /// The text with one owner's block replaced or taken out.
   std::string splice(size_t owner, const std::optional<std::string>& block) const;
};

using SharedSource = std::shared_ptr<const LogicSource>;

namespace logic_sources
{

/// Reads one of the battle's sources; throws DocumentError.
SharedSource of(const BattleProject& project, const std::string& file);

/// What keeps a source from being read, or nothing.
std::optional<LogicProblem> problem_of(const BattleProject& project, const std::string& file);

/// All of them, in the battle's order; throws DocumentError.
std::vector<SharedSource> all(const BattleProject& project);

} // namespace logic_sources

} // namespace jasper::battle_edits
