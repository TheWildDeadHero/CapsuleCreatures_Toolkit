/// @file
/// See blank_battle.h.
#include "battles/blank_battle.h"

#include "battles/blank_battle_files.h"
#include "battles/entry_tools.h"
#include "json/json_text.h"

namespace jasper::battle_edits::blank_battle
{

namespace
{

/// A file's data with a note of the template it was made from.
json::Object made(const char* text)
{
   json::Object from = *json::parse(blank_battle_files::kTemplate).object();
   json::Object data = *json::parse(text).object();
   data.set(kEditor,
            json::Object{{"template", json::Object{{"id", from.get("id")}, {"version", from.get("version")}}}});
   return data;
}

} // namespace

json::Object battle()
{
   return made(blank_battle_files::kBattle);
}

json::Object structure()
{
   return made(blank_battle_files::kStructure);
}

json::Object ruleset()
{
   return made(blank_battle_files::kRuleset);
}

} // namespace jasper::battle_edits::blank_battle
