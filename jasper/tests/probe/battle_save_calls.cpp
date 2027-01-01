/// @file
/// Test saves, for comparisons.
#include "battle_steps.h"
#include "battles/test_saves/save_bag.h"
#include "battles/test_saves/save_boxes.h"
#include "battles/test_saves/save_nursery.h"
#include "battles/test_saves/save_report.h"
#include "battles/test_saves/save_steps.h"
#include "battles/test_saves/test_save_files.h"
#include "calls.h"
#include "documents/document.h"
#include "files.h"
#include "saves/game_block.h"
#include "scripts/save_shapes.h"

namespace jasper::probe
{

using namespace battle_edits;

namespace
{

constexpr const char* kFile = "/tmp/save.json";

/// The save a request holds.
class GivenSave
{
public:
   explicit GivenSave(const json::Object& request)
      : document(*request.child("save"), kFile, test_save_files::kSchema), project(opened_battle(request))
   {
   }

   Document document;
   std::unique_ptr<BattleProject> project;
};

std::optional<std::string> text_at(const json::Array& step, size_t at)
{
   return at < step.size() && step[at].text() != nullptr ? std::optional(*step[at].text()) : std::nullopt;
}

std::optional<int64_t> number_at(const json::Array& step, size_t at)
{
   return at < step.size() && step[at].integer() != nullptr ? std::optional(*step[at].integer()) : std::nullopt;
}

/// The places of a step's arguments; its name is the first.
enum Argument : size_t
{
   kFirst = 1,
   kSecond,
   kThird,
   kFourth,
   kFifth,
};

void take(Document& save, const BattleProject& project, const json::Array& step)
{
   std::string what = *step[0].text();
   std::optional<std::string> name = text_at(step, kFirst);
   auto number = [&](size_t at) { return number_at(step, at).value_or(0); };

   if (what == "put")
   {
      save_bag::put(save, project, *name, number(kSecond));
   }
   else if (what == "take")
   {
      save_bag::take(save, *name, number(kSecond));
   }
   else if (what == "box")
   {
      save_boxes::put(save, project, *name, number(kSecond));
   }
   else if (what == "unbox")
   {
      save_boxes::remove(save, number(kFirst));
   }
   else if (what == "egg")
   {
      save_boxes::set_egg(save, project, number(kFirst), number_at(step, kSecond));
   }
   else if (what == "current")
   {
      save_boxes::set_current(save, project, number(kFirst));
   }
   else if (what == "steps")
   {
      save_steps::set(save, project, *name, number(kSecond));
   }
   else if (what == "leave")
   {
      LeftCreature creature = {*text_at(step, kThird), number(kFourth), number(kFifth)};
      save_nursery::put(save, project, name, number(kSecond), creature);
   }
   else if (what == "fetch")
   {
      save_nursery::take(save, project, name, number(kSecond));
   }
   else if (what == "result")
   {
      save_nursery::set_result(save, project, name, text_at(step, kSecond), number_at(step, kThird));
   }
   else
   {
      game_block::set(save, number(kFirst), number(kSecond), game_block::parse(*text_at(step, kThird)));
   }
}

} // namespace

json::Value edit_save(const json::Object& request)
{
   GivenSave given(request);
   json::Array results;

   for (const json::Value& step : *request.array("steps"))
   {
      try
      {
         given.document.edit("Step", [&] { take(given.document, *given.project, *step.array()); });
         results.add({});
      }
      catch (const DocumentError& error)
      {
         results.add(error.what());
      }
   }

   return json::Object{{"results", std::move(results)}, {"save", json::format_flat(given.document.data())}};
}

json::Value build_save_image(const json::Object& request)
{
   GivenSave given(request);
   std::string text;

   for (uint8_t byte : test_save_files::image(given.document, *given.project))
   {
      constexpr std::string_view kDigits = "0123456789abcdef";
      text += kDigits[byte / kDigits.size()];
      text += kDigits[byte % kDigits.size()];
   }

   return text;
}

json::Value check_save(const json::Object& request)
{
   GivenSave given(request);
   return json::Array::of(test_save_files::problems(given.document, *given.project));
}

json::Value report_save(const json::Object& request)
{
   auto [text, is_over] = save_report::of(*opened_battle(request));
   return json::Array{text, is_over};
}

json::Value create_save(const json::Object& request)
{
   std::shared_ptr<Document> made = test_save_files::create(*opened_battle(request), *request.text("name"));
   return json::Array{made->path().string(), read_text_file(made->path())};
}

json::Value list_save_shapes(const json::Object& request)
{
   return json::Array::of(save_shapes::lines(*request.text("path"), *request.text("engine")));
}

json::Value record_save_shapes(const json::Object& request)
{
   return save_shapes::record(*request.text("path"), *request.text("engine"));
}

} // namespace jasper::probe
