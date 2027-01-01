/// @file
/// See handlers_part.h.
#include "battle_panels/handlers_part.h"

#include <utility>

#include "battle_panels/fields.h"
#include "battles/content/point_handlers.h"
#include "collections.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr int kCodeColumn = 1;
constexpr const char* kComment = "#";

constexpr const char* kManifestNote =
   "Each runs at a ruleset point (the text after `point NAME` of a .ceffect point member); the entry's other logic is "
   "on Logic > Effects.";
constexpr const char* kLogicNote =
   "Each is a `point NAME` member of the entry's .ceffect logic (written into its logic block; a new block when it has "
   "none) and runs at a ruleset point whose sources take this kind. The entry's other logic is on Logic > Effects.";

/// Code on one line; a comment would take in what follows it.
std::string one_line(const std::string& code)
{
   if (code.find(kComment) != std::string::npos)
   {
      return code;
   }

   std::vector<std::string> lines = mapped(split(code, '\n'), [](const std::string& line) { return trimmed(line); });
   return join(kept(lines, [](const std::string& line) { return !line.empty(); }), " ");
}

} // namespace

HandlersPart::HandlersPart(BattlePanel& panel, std::string list)
   : panel_(panel), list_(std::move(list)), rows_(panel, "point handlers")
{
}

Node HandlersPart::node(const BattleProject& battle, const std::string& name)
{
   bool is_manifest = contains(point_handlers::in_manifest(), list_);
   std::string title = is_manifest ? "Manifest point handlers" : "Point handlers (effect logic)";
   std::vector<PointHandler> handlers;

   try
   {
      handlers = point_handlers::of(battle, {list_, name});
   }
   catch (const StudioError& error)
   {
      return fields::group(title, {nodes::label(error.what(), TextStyle::Error)});
   }

   std::vector<std::string> choices = point_handlers::choices(battle, list_);
   RowActions actions;
   actions.commit = [this, name](int row, int column, const std::string& text)
   {
      bool is_code = column == kCodeColumn;
      change(name, row, is_code ? std::nullopt : std::optional(text), is_code ? std::optional(text) : std::nullopt);
   };
   actions.add = [this, name, choices]
   {
      panel_.edit("Add point handler", [&]
      {
         point_handlers::add(panel_.project(), {list_, name}, {choices.front(), point_handlers::kNewCode});
      });
   };
   actions.full = choices.empty() ? std::optional<std::string>("the ruleset has no point for this kind")
                                  : std::nullopt;
   actions.remove = [this, name](int row)
   {
      panel_.edit("Remove point handler", [&] { point_handlers::remove(panel_.project(), {list_, name}, row); });
   };
   actions.move = [this, name](int row, int by)
   {
      panel_.edit("Move point handler", [&] { point_handlers::move(panel_.project(), {list_, name}, row, by); });
   };
   Rows rows = mapped(handlers, [](const PointHandler& one)
   {
      return Cells{{.text = one.point}, {.text = one_line(one.code), .tip = one.code}};
   });
   return fields::group(title, {
      fields::note(is_manifest ? kManifestNote : kLogicNote),
      rows_.node({{.title = "Point", .options = choices}, {.title = "Code (after point NAME)", .is_text = true}},
                 std::move(rows), actions),
   });
}

void HandlersPart::change(const std::string& name, int row, const std::optional<std::string>& point,
                          const std::optional<std::string>& code) const
{
   panel_.edit(point ? "Point handler point" : "Point handler code",
               [&] { point_handlers::set(panel_.project(), {list_, name}, row, point, code); });
}

} // namespace jasper::battle_edits::views
