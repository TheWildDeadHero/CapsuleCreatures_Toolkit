/// @file
/// Tests of the JSON values and their layout.
#include "checks.h"
#include "errors.h"
#include "json/json_text.h"

using namespace jasper;

TEST(decimals_are_written_as_python_writes_them)
{
   const std::pair<double, std::string> cases[] = {
      {1.0, "1.0"},       {-0.0, "-0.0"},       {0.1, "0.1"},         {100.0, "100.0"},
      {1234.5, "1234.5"}, {0.0001, "0.0001"},   {0.00001, "1e-05"},   {1.5e-7, "1.5e-07"},
      {1e15, "1000000000000000.0"},             {1e16, "1e+16"},      {-2.5e22, "-2.5e+22"},
   };

   for (const auto& [number, text] : cases)
   {
      CHECK_EQUAL(text, json::format(number));
   }
}

TEST(whole_numbers_keep_their_type_and_size)
{
   std::string text = "[1, 1.0, 123456789012345678901234567890]";
   json::Value value = json::parse(text);
   const json::Array& list = *value.array();
   CHECK(list[0].integer() != nullptr);
   CHECK(list[1].decimal() != nullptr);
   CHECK(list[2].big() != nullptr);
   CHECK_EQUAL(text, json::format(value));
}

TEST(long_lines_break_and_key_order_stays)
{
   json::Object value = {{"b", json::Array::repeat("0123456789", 12)}, {"a", 1}};
   std::string text = json::format(value);
   CHECK(text.starts_with("{\n  \"b\": [\n    \"0123456789\",\n"));
   CHECK(text.ends_with("\n  ],\n  \"a\": 1\n}"));
}

TEST(copies_share_nothing_that_changes)
{
   json::Object original = {{"list", json::Array{1}}};
   json::Object copy = original;
   copy.edit_array("list")->add(2);
   CHECK(!(original == copy));
   CHECK_EQUAL(1u, original.array("list")->size());
}

TEST(text_that_is_no_json_is_refused)
{
   for (const char* text : {"", "{", "[1,]", "{\"a\" 1}", "nul", "01", "\"\\x\"", "[1] 2", "\"\\ud800\\u0041"})
   {
      CHECK(tests::throws<JsonError>([&] { json::parse(text); }));
   }
}
