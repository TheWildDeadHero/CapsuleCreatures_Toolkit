/// @file
/// A small test runner: TEST(name) { ... } defines a test, CHECK...() lines report what does not hold and go on.
#pragma once

#include <functional>
#include <sstream>
#include <string>
#include <vector>

namespace jasper::tests
{

/// A test of the program.
struct Test
{
   std::string name;
   std::function<void()> run;
};

/// Every test, in the order they were defined.
std::vector<Test>& all();

/// Notes a check that failed in the running test.
void fail(const char* file, int line, const std::string& what);

/// Defines a test when the program starts.
struct Registration
{
   Registration(const char* name, std::function<void()> run)
   {
      all().push_back({name, std::move(run)});
   }
};

/// A value in a message: itself when it can be printed, else a word.
template <typename T>
std::string shown(const T& value)
{
   if constexpr (requires(std::ostringstream& stream) { stream << value; })
   {
      std::ostringstream stream;
      stream << value;
      return stream.str();
   }
   else
   {
      return "(a value)";
   }
}

template <typename A, typename B>
void check_equal(const A& first, const B& second, const char* text, const char* file, int line)
{
   if (!(first == second))
   {
      fail(file, line, std::string(text) + " differ: " + shown(first) + " and " + shown(second));
   }
}

/// Whether some code throws a certain exception.
template <typename Error>
bool throws(const std::function<void()>& code)
{
   try
   {
      code();
   }
   catch (const Error&)
   {
      return true;
   }

   return false;
}

} // namespace jasper::tests

#define TEST(name)                                                                  \
   static void name();                                                              \
   static const jasper::tests::Registration name##_registration(#name, name);       \
   static void name()

#define CHECK(condition)                                                            \
   ((condition) ? void() : jasper::tests::fail(__FILE__, __LINE__, #condition " does not hold"))

#define CHECK_EQUAL(first, second)                                                  \
   jasper::tests::check_equal((first), (second), #first " and " #second, __FILE__, __LINE__)
