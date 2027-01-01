/// @file
/// Uses the Scripts page as a person does, on a small game with a small engine beside it.
#include "battles/battle_project.h"
#include "checks.h"
#include "files.h"
#include "json/json_text.h"
#include "pages/placeholders_panel.h"
#include "pages/scripts_page.h"
#include "panels/silent_host.h"
#include "scripts/script_machine.h"
#include "test_world.h"
#include "text.h"

using namespace jasper;

namespace
{

constexpr std::string_view kManifest =
   "{\n"
   "  \"schema\": \"capsule.scripts/1\",\n"
   "  \"sources\": [\n"
   "    \"main.cscript\"\n"
   "  ],\n"
   "  \"placeholders\": {\n"
   "    \"player\": {\n"
   "      \"name\": 7\n"
   "    }\n"
   "  },\n"
   "  \"terms\": {\n"
   "    \"rival\": \"Rowan\"\n"
   "  }\n"
   "}\n";

constexpr std::string_view kSource = R"(flag met;
script greet {
   if !flag(met) { msgbox "Hi {player}, {@rival}!"; set flag(met); }
   close_msg;
}
)";

const std::vector<std::string> kOperations = {"End", "Return", "Goto", "Call", "Jump", "SetVar", "IfFlagClear",
                                              "Delay", "SetFlag", "TriggerTrue", "IfCompare", "RoleBits"};

const std::vector<std::pair<std::string, std::string>> kConstants = {
   {"kNoVar", "0xFFFF"}, {"kMaxStack", "32"}, {"kOpConst8", "0"}, {"kOpConst16", "1"}, {"kOpConst32", "2"},
   {"kOpVar", "3"}, {"kMaxTriggers", "8"}, {"kMaxTriggerDeps", "8"}, {"kMaxCounters", "4"}, {"kMaxStats", "8"},
   {"kMaxGameNameKinds", "4"},
};

const std::vector<std::pair<std::string, std::vector<std::string>>> kWords = {
   {"Lifetime", {"permanent", "daily", "area", "map", "session"}}, {"Compare", {"==", "!=", "<", "<=", ">", ">="}},
   {"TriggerKind", {"on_load", "on_frame"}},
};

/// A small part of an engine's script machine.
json::Object machine()
{
   json::Array operations, enums, items;

   for (const std::string& name : kOperations)
   {
      operations.add(json::Object{{"id", static_cast<int>(operations.size())}, {"name", name}});
   }

   for (const auto& [name, words] : kWords)
   {
      json::Array values;

      for (const std::string& word : words)
      {
         values.add(json::Object{{"word", word}});
      }

      enums.add(json::Object{{"name", name}, {"values", values}});
   }

   for (const auto& [name, value] : kConstants)
   {
      items.add(json::Object{{"name", name}, {"value", value}});
   }

   return {{"ops", operations}, {"enums", enums}, {"constants", json::Array{json::Object{{"items", items}}}}};
}

/// A code page of the ASCII characters.
json::Object code_page()
{
   std::string characters;

   for (char c = ' '; c <= '~'; c++)
   {
      characters += c;
   }

   return {{"schema", "capsule.codepage/1"}, {"id", "ascii"},
           {"ranges", json::Array{json::Object{{"first", "0x20"}, {"chars", characters}}}}};
}

using Fill = SilentHost::Fill;

const std::string kMain = message(ScriptsPage::kSource, "main.cscript");

struct Open
{
   tests::TestWorld files;
   SilentHost host;
   ScriptsPage page;

   Open()
   {
      files.write(message("engine/", ScriptMachine::kManifest), json::format(machine()));
      files.write("engine/assets/text/ascii.codepage.json", json::format(code_page()));
      files.write("game/data/scripts.json", kManifest);
      files.write("game/data/main.cscript", kSource);
      page.set_host(&host);
      page.open(files.path("game/data/scripts.json"));
   }

   std::string source() const
   {
      return page.project()->texts().at("main.cscript");
   }

   std::string saved(const std::string& name) const
   {
      return read_text_file(files.path("game/data/" + name));
   }

   void type(const std::string& text)
   {
      code_of(page.view(), kMain).commit(text);
   }

   std::vector<std::string> problems()
   {
      std::vector<std::string> reasons;

      for (const auto& row : table_of(page.view(), ScriptsPage::kProblems).rows)
      {
         reasons.push_back(row.back().text);
      }

      return reasons;
   }

   bool contains(const std::string& part) const
   {
      return source().find(part) != std::string::npos;
   }
};

} // namespace

TEST(a_game_with_scripts_opens_and_compiles)
{
   Open open;
   CHECK(open.page.checked()->diagnostics.empty());
   CHECK(open.page.checked()->bank.has_value());
   CHECK_EQUAL(join(open.page.checked()->outline.names(ScriptOutline::Kind::Script), ","), "greet");
   CHECK(!open.page.dirty());
}

TEST(typing_a_script_is_checked_after_a_pause_and_is_one_step)
{
   Open open;
   open.type(open.source() + "script a { cal");
   open.type(std::string(kSource) + "script a { call b; }");
   CHECK(open.problems().empty());
   open.host.run_waiting();
   CHECK_EQUAL(join(open.problems(), ","), "unknown script 'b'");
   open.page.undo();
   CHECK_EQUAL(open.source(), kSource);
   CHECK(!open.page.dirty());
}

TEST(a_game_without_battles_names_its_record_in_a_file)
{
   Open open;
   open.files.write("game/data/scripts.json", R"({"schema": "capsule.scripts/1", "sources": ["main.cscript"],
                                                  "record_layout": "layout.json"})");
   open.files.write("game/data/layout.json", R"({"schema": "capsule.record-layout/1", "stats": ["hp"],
      "monster_layout": {"party_size": 2, "roles": ["level", {"custom": "ribbons", "width": 32}]}})");
   open.files.write("game/data/main.cscript", "var a : u32;\nscript s { role_get(1, ribbons) bits 0 16 -> var(a); }\n");
   open.page.open(open.files.path("game/data/scripts.json"));
   CHECK_EQUAL(join(open.problems(), ","), "");
   open.type("var a : u32;\nscript s { role_get(1, ribbons) bits 4 31 -> var(a); role_get(0, moves) -> var(a); }\n");
   open.host.run_waiting();
   CHECK_EQUAL(join(open.problems(), "; "),
               "role_get: bits 4 31 do not fit the role (32 bits, at most 31 at once); role_get: 'moves' is not a "
               "record role (level, ribbons)");
}

TEST(a_script_problem_shows_its_place)
{
   Open open;
   open.type("script a {\n   call b;\n}\n");
   open.host.run_waiting();
   table_of(open.page.view(), ScriptsPage::kProblems).activate(0);
   CodeNode code = code_of(open.page.view(), kMain);
   CHECK_EQUAL(code.target->line, 2);
   CHECK_EQUAL(code.marks.at(0).message, "unknown script 'b'");
}

TEST(a_flag_is_declared_and_renamed_everywhere)
{
   Open open;
   open.host.answer(Fill([](Panel& form)
   {
      enter(form.view(), "Name", "seen");
      pick(form.view(), "Lifetime", "daily");
   }));
   press(open.page.view(), "Declare flag or variable...");
   CHECK(open.source().ends_with("flag seen : daily;\n"));

   open.host.answer(std::string("met"));
   open.host.answer(std::string("known"));
   press(open.page.view(), "Rename...");
   CHECK(open.contains("flag known;"));
   CHECK(open.contains("if !flag(known)"));
   CHECK(open.contains("set flag(known);"));
}

TEST(a_script_name_in_use_is_refused)
{
   Open open;
   open.host.answer(Fill([](Panel& form) { enter(form.view(), "Name", "greet"); }));
   press(open.page.view(), "Declare flag or variable...");
   CHECK_EQUAL(open.host.asked().back(), "Declare: 'greet' is declared already");
   CHECK(!open.page.dirty());
}

TEST(script_settings_leave_out_what_the_engine_does_anyway)
{
   Open open;
   tick(open.page.view(), "Warn about unused flags and variables", false);
   pick(open.page.view(), "random(n)", "modulo");
   CHECK(open.page.project()->manifest().get("warn_unused") == json::Value(false));
   CHECK(open.page.project()->manifest().child("vm")->get("random").is("modulo"));
   tick(open.page.view(), "Warn about unused flags and variables", true);
   pick(open.page.view(), "random(n)", "scaled");
   CHECK(!open.page.dirty());
}

TEST(a_placeholder_is_renamed_in_the_texts)
{
   Open open;
   show_tab(open.page.view(), ScriptsPage::kPlaceholders);
   table_of(open.page.view(), PlaceholdersPanel::kPlaceholders).commit(0, 0, "hero");
   CHECK(open.contains("Hi {hero}, {@rival}!"));
   open.page.save();
   CHECK(open.saved("scripts.json").find("\"hero\": {\n      \"name\": 7\n    }") != std::string::npos);
   CHECK(open.saved("main.cscript").find("{hero}") != std::string::npos);
}

TEST(what_a_text_uses_is_not_removed)
{
   Open open;
   show_tab(open.page.view(), ScriptsPage::kPlaceholders);
   table_of(open.page.view(), PlaceholdersPanel::kPlaceholders).select(0);
   press(open.page.view(), "Remove");
   CHECK_EQUAL(open.host.asked().back(), "Remove placeholder: {player} is still used: main.cscript line 3");
   table_of(open.page.view(), PlaceholdersPanel::kTerms).select(0);
   press(open.page.view(), "Remove term");
   CHECK_EQUAL(open.host.asked().back(), "Remove term: term 'rival' is still used: main.cscript line 3");
}

TEST(completion_knows_the_place_and_the_names)
{
   Open open;
   CodeNode code = code_of(open.page.view(), kMain);
   CHECK_EQUAL(join(code.complete("script x { goto gr"), ","), "greet");
   CHECK_EQUAL(join(code.complete("script x { if flag("), ","), "met");
   CHECK_EQUAL(join(code.complete("flag seen : d"), ","), "daily");
   CHECK_EQUAL(join(code.complete("movement m { face o"), ","), "original");
   CHECK(code.complete("script x { // go").empty());
   CHECK(code.help("movement m { ", "in_place").has_value());
}

TEST(script_colors_follow_the_language)
{
   using Kind = CodeNode::SpanKind;
   Open open;
   CodeNode code = code_of(open.page.view(), kMain);

   auto shown = [&](const std::string& text)
   {
      std::string found;

      for (const CodeNode::Span& span : code.color(text))
      {
         found += message(static_cast<int>(span.kind), "[", text.substr(span.start, span.length), "]");
      }

      return found;
   };

   auto part = [](Kind kind, const std::string& text) { return message(static_cast<int>(kind), "[", text, "]"); };
   CHECK_EQUAL(shown("flag a:daily; // b"), part(Kind::Keyword, "flag") + part(Kind::Type, "daily") +
                                            part(Kind::Comment, "// b"));
   CHECK_EQUAL(shown("msg text:Hi 3 \"é\" x9 -0x1F 1x"),
               part(Kind::Keyword, "msg") + part(Kind::Reference, "text:Hi") + part(Kind::Number, "3") +
               part(Kind::Text, "\"é\"") + part(Kind::Number, "-0x1F"));
}

TEST(a_scripts_manifest_is_written_as_the_other_editors_write_it)
{
   Open open;
   enter(open.page.view(), "Game", "é");
   open.page.save();
   std::string wanted(kManifest);
   std::string end = "\"Rowan\"\n  }";
   wanted.replace(wanted.find(end), end.size(), end + ",\n  \"game\": \"\\u00e9\"");
   CHECK_EQUAL(open.saved("scripts.json"), wanted);
}

TEST(a_script_rename_is_followed_in_the_battle_data)
{
   Open open;
   battle_edits::BattleProject::create(open.files.path("game/data/battle.json"));
   std::filesystem::path file = open.files.path("game/data/structure.json");
   std::shared_ptr<Document> structure = Document::open(file, "capsule.structure/1");
   structure->edit("Action", [&]
   {
      structure->edit_data().set("field_actions", json::Array{json::Object{{"name", "chop"}, {"script", "greet"}}});
   });
   structure->save();
   std::string manifest(kManifest);
   manifest.insert(manifest.find("\"sources\""), "\"battle\": \"battle.json\",\n  ");
   open.files.write("game/data/scripts.json", manifest);
   open.page.open(open.files.path("game/data/scripts.json"));
   open.host.answer(std::string("greet"));
   open.host.answer(std::string("welcome"));
   press(open.page.view(), "Rename...");

   CHECK(open.contains("script welcome {"));
   auto script = [&file]
   {
      return json::parse(read_text_file(file)).object()->objects("field_actions").front()->text_or("script", "");
   };
   CHECK_EQUAL(script(), "greet");
   open.page.save();
   CHECK_EQUAL(script(), "welcome");
}
