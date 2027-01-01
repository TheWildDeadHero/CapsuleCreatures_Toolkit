/// @file
/// Changes of a game's bestiary, each one undo step. What breaks the bestiary is refused with a DocumentError.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "bestiaries/bestiary.h"
#include "json/value.h"

namespace jasper::bestiary_edits
{

using OptionalText = std::optional<std::string>;
using OptionalTexts = std::optional<std::vector<std::string>>;
using Place = std::optional<int>;   ///< In a list; nothing: at its end.

/// @name Entries
/// @return where applicable, the entry's place
///@{
int add_entry(Bestiary& bestiary, const std::string& key, const OptionalText& species = {}, const Place& place = {});
void remove_entry(Bestiary& bestiary, const std::string& key);
int move_entry(Bestiary& bestiary, const std::string& key, int by);

/// @param species         nothing: as it is
/// @param clears_species  takes its species away
void set_entry(Bestiary& bestiary, const std::string& key, const OptionalText& new_key, const OptionalText& species,
               bool clears_species = false);

/// Adds an entry for each species that none names. @return their keys
std::vector<std::string> fill_entries(Bestiary& bestiary);
///@}

/// @name Dexes
/// @param keys  its entries in their order; nothing: every entry
///@{
void add_dex(Bestiary& bestiary, const std::string& dex, const OptionalTexts& keys = {});
void remove_dex(Bestiary& bestiary, const std::string& name);
void rename_dex(Bestiary& bestiary, const std::string& old, const std::string& new_name);
int move_dex(Bestiary& bestiary, const std::string& name, int by);
void set_dex(Bestiary& bestiary, const std::string& name, const OptionalTexts& keys);
void add_to_dex(Bestiary& bestiary, const std::string& name, const std::string& key, const Place& place = {});
void remove_from_dex(Bestiary& bestiary, const std::string& name, const std::string& key);
int move_in_dex(Bestiary& bestiary, const std::string& name, const std::string& key, int by);
///@}

/// @name Parameters
/// @return where applicable, how many values went or followed
///@{
const std::vector<std::string>& parameter_kinds();

/// The settings of a kind besides its name and kind, sorted.
std::vector<std::string> settings_of(const std::string& kind);
void add_parameter(Bestiary& bestiary, const std::string& parameter, const std::string& kind,
                   const json::Object& settings = {}, const Place& place = {});
int remove_parameter(Bestiary& bestiary, const std::string& name);
int rename_parameter(Bestiary& bestiary, const std::string& old, const std::string& new_name);
int move_parameter(Bestiary& bestiary, const std::string& name, int by);

/// @param settings  those to change; null takes one away
int set_parameter(Bestiary& bestiary, const std::string& name, const OptionalText& kind, const json::Object& settings,
                  bool drops_values = false);

/// @param value  null takes it away
void set_value(Bestiary& bestiary, const std::string& key, const std::string& parameter, const json::Value& value);
///@}

/// @name Areas
///@{
void add_area(Bestiary& bestiary, const std::string& area, const std::vector<std::string>& maps = {});
void remove_area(Bestiary& bestiary, const std::string& name);

/// @return how many values followed
int rename_area(Bestiary& bestiary, const std::string& old, const std::string& new_name);
int move_area(Bestiary& bestiary, const std::string& name, int by);
void set_area_maps(Bestiary& bestiary, const std::string& name, const std::vector<std::string>& maps);
void set_area_map(Bestiary& bestiary, const std::string& name, const std::string& map, bool is_in);
///@}

/// @name Functions
/// @return where applicable, how many values went or followed
///@{
void add_function(Bestiary& bestiary, const std::string& function, const std::string& kind);
int remove_function(Bestiary& bestiary, const std::string& name);
int rename_function(Bestiary& bestiary, const std::string& old, const std::string& new_name);
///@}

/// @name The habitat of an entry, and the tiers
///@{
struct HabitatChanges
{
   std::vector<std::string> added;
   std::vector<std::string> removed;
   bool is_hidden;
};

HabitatChanges habitat_changes(const Bestiary& bestiary, const std::string& key);

/// @param add, remove, clear  areas to add, to take out and to leave as they are computed
/// @param hidden              nothing: as it is
void change_habitat(Bestiary& bestiary, const std::string& key, const std::vector<std::string>& add,
                    const std::vector<std::string>& remove, const std::vector<std::string>& clear,
                    const std::optional<bool>& hidden = {});
void add_tier(Bestiary& bestiary, const std::string& tier, const json::Value& least, const Place& place = {});
void remove_tier(Bestiary& bestiary, const std::string& name);

/// @param least  null: as it is
void set_tier(Bestiary& bestiary, const std::string& name, const OptionalText& new_name, const json::Value& least);
int move_tier(Bestiary& bestiary, const std::string& name, int by);
int clear_tiers(Bestiary& bestiary);
///@}

/// @name The rules of the reveal function, by place
/// @param shown  parameters and functions
///@{
int add_rule(Bestiary& bestiary, const std::vector<std::string>& shown, const json::Value& when,
             const Place& place = {});
void remove_rule(Bestiary& bestiary, int rule);
void set_rule(Bestiary& bestiary, int rule, const OptionalTexts& shown, const json::Value& when);
int move_rule(Bestiary& bestiary, int rule, int by);
///@}

/// @name Research
///@{
/// What to change of a task; what is missing or null stays. An empty move or an empty list of entries goes.
struct TaskSettings
{
   OptionalText event = {};
   OptionalText counter = {};
   std::optional<json::Array> steps = {};
   json::Value points = {};
   OptionalText move = {};
   OptionalTexts entries = {};
};

int add_task(Bestiary& bestiary, const std::string& task, const TaskSettings& settings, const Place& place = {});
void remove_task(Bestiary& bestiary, const std::string& name);
void set_task(Bestiary& bestiary, const std::string& name, const OptionalText& new_name,
              const TaskSettings& settings);
int move_task(Bestiary& bestiary, const std::string& name, int by);
void set_levels(Bestiary& bestiary, const json::Array& levels);
///@}

} // namespace jasper::bestiary_edits
