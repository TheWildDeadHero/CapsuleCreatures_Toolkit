/// @file
/// The owners of a battle's effect logic: their blocks in the effect sources.
#pragma once

#include <functional>
#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "battles/logic/logic_source.h"
#include "json/value.h"

namespace jasper::battle_edits
{

/// An owner for a list.
struct OwnerRow
{
   std::string kind;
   std::string name;
   std::string file;
   int line;
   int handlers;

   /// What the functions below know it by.
   std::string id() const;
};

/// A handler of an owner for a list.
struct HandlerRow
{
   int index;            ///< Its place in the owner's tree, comments counted.
   std::string member;   ///< "on", "phase", "point" or "sub".
   std::string name;
   bool per_foe;
   std::string when;
   int statements;
};

namespace logic_owners
{

/// What a member of an owner can be.
const std::vector<std::string>& members();

/// The kinds of owners a battle has.
const std::vector<std::string>& kinds();

/// The owners, or those of one kind.
std::vector<OwnerRow> all(const BattleProject& project, const std::optional<std::string>& kind = std::nullopt);

bool has(const BattleProject& project, const std::string& kind, const std::string& name);

/// An owner's source, and its place among the source's owners.
struct Found
{
   SharedSource source;
   size_t index;

   const LogicSource::Owner& owner() const;
};

/// Finds an owner by "KIND:NAME", or by its name when only one has it; throws DocumentError.
Found find(const BattleProject& project, const std::string& id);

/// The syntax tree of an owner.
json::Object tree_of(const BattleProject& project, const std::string& id);

std::string text_of(const BattleProject& project, const std::string& id);

/// @name Changes
///@{
void set_tree(BattleProject& project, const std::string& id, const json::Object& tree,
              const std::string& label = "Edit logic");
void change(BattleProject& project, const std::string& id, const std::string& label,
            const std::function<void(json::Object&)>& change);
void set_text(BattleProject& project, const std::string& id, const std::string& text,
              const std::string& label = "Edit logic");

/// Gives something logic.
/// @param file  the source to write it into; nothing takes the one that holds the others of its kind
/// @return the source it went into
std::string add(BattleProject& project, const std::string& kind, const std::string& name,
                const std::optional<std::string>& file = std::nullopt, const std::string& label = "Add logic",
                const json::Array& handlers = {});
void remove(BattleProject& project, const std::string& id, const std::string& label = "Remove logic");

/// Gives the logic to another entry of its kind.
void rename(BattleProject& project, const std::string& id, const std::string& name,
            const std::string& label = "Rename logic");

/// Writes the sources as the formatter would.
/// @param writes  false only finds them
/// @return the sources that differ
std::vector<std::string> format_all(BattleProject& project, bool writes, const std::string& label = "Format logic");

/// Gives a source a new text, as a step to undo.
void write(Document& source, const std::string& text, const std::string& label);
///@}

std::vector<HandlerRow> handlers(const BattleProject& project, const std::string& id);

/// The hooks, phases, points and subs of every owner, by kind and name.
std::map<std::pair<std::string, std::string>, std::vector<std::string>> member_names(const BattleProject& project);

/// The names that can have logic of a kind.
std::vector<std::string> entry_names(const BattleProject& project, const std::string& kind);

/// The list a kind's entries are in.
std::string list_of(const std::string& kind);

} // namespace logic_owners

} // namespace jasper::battle_edits
