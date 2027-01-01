/// @file
/// Runs every test, or those whose names contain the first argument.
#include <cstdio>
#include <cstdlib>
#include <exception>

#include "checks.h"

namespace
{

int failures = 0;

} // namespace

namespace jasper::tests
{

std::vector<Test>& all()
{
   static std::vector<Test> tests;
   return tests;
}

void fail(const char* file, int line, const std::string& what)
{
   failures++;
   std::printf("%s:%d: %s\n", file, line, what.c_str());
}

} // namespace jasper::tests

int main(int count, char** arguments)
{
   std::string wanted = count > 1 ? arguments[1] : "";
   int failed_tests = 0;
   int run = 0;

   // What the developer set for the editor itself must not change what a test sees.
   for (const char* variable : {"CAPSULE_ENGINE", "CAPSULE_REFERENCE"})
   {
      unsetenv(variable);
   }

   for (const jasper::tests::Test& test : jasper::tests::all())
   {
      if (test.name.find(wanted) == std::string::npos)
      {
         continue;
      }

      int before = failures;
      run++;

      try
      {
         test.run();
      }
      catch (const std::exception& e)
      {
         jasper::tests::fail(test.name.c_str(), 0, e.what());
      }

      if (failures != before)
      {
         failed_tests++;
         std::printf("FAILED %s\n", test.name.c_str());
      }
   }

   std::printf("%d tests, %d failed\n", run, failed_tests);

   // A filter that matches nothing must not look like success.
   return failed_tests == 0 && run > 0 ? 0 : 1;
}
