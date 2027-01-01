/// @file
/// Changes of a world's wild encounters: how creatures are met, each map's encounter tables and the tables maps share.
/// Functions that take a manifest belong inside its document's edit(); those that take the world make their own steps.
///
/// What tables give, and what is odd about them, is in encounter_words.h.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper
{

class Document;
class World;

} // namespace jasper

namespace jasper::encounter_edits
{

/// @name Keys of encounter files and entries
///@{
inline constexpr const char* kTables = "tables";
inline constexpr const char* kTable = "table";
inline constexpr const char* kEntries = "entries";
inline constexpr const char* kEncounters = "encounters";
///@}

/// The odds a new table has.
inline constexpr const char* kNewRate = "1/10";

/// What tables name besides species.
enum class Named
{
   Method,
   Condition,
   Shared,
};

/// What a message calls one: "method", "condition" or "shared table".
std::string what(Named kind);

/// @name The world's settings
///@{

/// How creatures are met; a world that does not say has steps.
std::vector<json::Object> methods(const json::Object& world);
std::vector<std::string> method_names(const json::Object& world);

/// What rolls a method.
std::string trigger(const json::Object& method);
void add_method(json::Object& world, const std::string& name, const std::string& trigger);

/// Changes what rolls a method, and the movement modes it works for; nothing: all of them.
void set_method(json::Object& world, const std::string& name, const std::string& trigger,
                const std::optional<std::vector<std::string>>& vehicles);

std::vector<std::string> conditions(const json::Object& world);
void add_condition(json::Object& world, const std::string& name);

/// The battle data the species come from, relative to the world, or nothing.
std::optional<std::string> battle_file(const json::Object& world);
void set_battle(json::Object& world, const std::string& relative);

/// The species encounters may name.
struct KnownSpecies
{
   std::vector<std::string> names;
   int level_max;
};

/// Reads the world's battle data; without any, no species is known. Throws ManifestError.
KnownSpecies species(const World& world);
///@}

/// @name Files
///@{

/// A map's encounter file, or null when it has none.
Document* file(World& world, const std::string& map);

/// A map's encounter file; a map without one gets it.
Document& file_or_new(World& world, const std::string& map);

/// The file of the tables maps share, or null when there is none.
Document* shared_file(World& world);

/// The file of the shared tables; a world without one gets it.
Document& shared_file_or_new(World& world);

/// An encounter file with the map it belongs to; the shared one has none.
struct Owned
{
   std::optional<std::string> map;
   Document* file;
};

std::vector<Owned> files(World& world);

/// The tables of a file, or none without one. They are good until it changes.
std::vector<const json::Object*> tables(const Document* file);

/// The names of the tables maps share.
std::vector<std::string> shared_names(World& world);
///@}

/// @name Tables
///@{

/// A table's label, which only the editors show.
std::string label(const json::Object& table);

/// Adds a table to a map's file.
/// @param shared  the shared table it rolls, or nothing: its own entries
/// @return its place in the file
int add_table(json::Object& file, int64_t slot, const std::string& method, const json::Value& rate = kNewRate,
              const std::string& label = "", const std::optional<std::string>& shared = std::nullopt);

/// Adds a table to the shared file.
/// @return its place in the file
int add_shared(json::Object& file, const std::string& name, const json::Value& rate = kNewRate);
void remove_table(json::Object& file, int index);

/// What changes of a map's table; what is not given stays.
struct TableChange
{
   std::optional<int64_t> slot = {};
   std::optional<std::string> method = {};
   std::optional<json::Value> rate = {};   ///< Null: the shared table's odds.
   std::optional<std::string> label = {};
};

void set_table(json::Object& file, int index, const TableChange& change);
void set_shared_rate(json::Object& file, int index, const json::Value& rate);

/// Makes a map's table roll a shared one; its own entries and odds go.
void link(json::Object& file, int index, const std::string& name);

/// Copies the shared table a map's table rolls into it.
void unlink(World& world, json::Object& file, int index);

/// The odds and entries a table rolls with.
struct Rolled
{
   json::Value rate;
   std::vector<json::Object> entries;
};

Rolled resolved(World& world, const json::Object& table);
///@}

/// @name Entries
///@{

/// Adds an entry.
/// @param fields  what it has besides species, levels and weight
/// @return its place in the table
int add_entry(json::Object& file, int index, const std::string& species, const json::Value& levels,
              const json::Value& weight, const json::Object& fields = {});

/// Changes fields of an entry: species, levels, weight, requires, excludes and modifiers. An empty list goes.
void set_entry(json::Object& file, int index, int number, const json::Object& fields);
void remove_entry(json::Object& file, int index, int number);

/// Moves an entry up or down; at the end of the list it stays.
/// @return its new place
int move_entry(json::Object& file, int index, int number, int delta);
///@}

/// @name Methods, conditions and shared tables by name
///@{

/// Renames one, in every table that uses it too, as one undo step.
void rename(World& world, Named kind, const std::string& old_name, const std::string& new_name);

/// Removes one that nothing uses.
void remove(World& world, Named kind, const std::string& name);
///@}

} // namespace jasper::encounter_edits
