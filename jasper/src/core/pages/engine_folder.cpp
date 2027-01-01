/// @file
/// See engine_folder.h.
#include "pages/engine_folder.h"

#include <algorithm>
#include <array>
#include <cstdlib>
#include <regex>
#include <vector>

#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "scripts/script_machine.h"
#include "text.h"

namespace jasper::engine_folder
{

namespace
{

/// Names an engine checkout that is used before all others.
constexpr const char* kVariable = "CAPSULE_ENGINE";

/// The engine's folder beside the toolkit: inside the CapsuleCreatures repository, and on its own.
constexpr std::array<const char*, 2> kNames = {"engine", "CapsuleCreatures_Engine"};
constexpr const char* kDefaultPage = "assets/text/ascii.codepage.json";

/// The base a whole number of a C++ source is written in.
int base_of(const std::string& digits)
{
   constexpr int kBinary = 2;
   constexpr int kOctal = 8;
   constexpr int kDecimal = 10;
   constexpr int kHexadecimal = 16;

   if (digits.size() == 1 || digits.front() != '0')
   {
      return kDecimal;
   }

   switch (digits[1])
   {
   case 'x':
   case 'X':
      return kHexadecimal;

   case 'b':
   case 'B':
      return kBinary;

   default:
      return kOctal;
   }
}

} // namespace

std::filesystem::path find(const std::filesystem::path& file, const std::filesystem::path& shipped)
{
   std::vector<std::filesystem::path> places;

   if (const char* named = std::getenv(kVariable); named != nullptr && *named != '\0')
   {
      places.emplace_back(named);
   }

   std::filesystem::path folder = full_path(file).parent_path();
   bool is_root = false;

   while (!is_root)
   {
      places.push_back(folder);
      std::ranges::transform(kNames, std::back_inserter(places), [&](const char* name) { return folder / name; });
      is_root = !folder.has_relative_path();
      folder = folder.parent_path();
   }

   if (!shipped.empty())
   {
      places.push_back(shipped);
   }

   auto found = std::ranges::find_if(places, [](const std::filesystem::path& place)
   {
      return is_there(place / ScriptMachine::kManifest);
   });

   if (found == places.end())
   {
      throw DocumentError(message("The CapsuleCreatures engine was not found. Keep it in a folder named \"",
                                  kNames.front(), "\" or \"", kNames.back(), "\" beside the game's folder, or name its "
                                  "place in ", kVariable, "."));
   }

   return *found;
}

int64_t header_constant(const std::filesystem::path& engine, const std::string& header, const std::string& name,
                        int64_t missing)
{
   constexpr const char* kIncludes = "include";
   std::string text;

   try
   {
      text = read_text_file(engine / kIncludes / header);
   }
   catch (const FileError&)
   {
      return missing;
   }

   std::regex constant("\\b" + name + R"(\s*=\s*(0[xX][0-9a-fA-F']+|0[bB][01']+|\d[\d']*)[uUlL]*\b)");
   std::smatch found;

   if (!std::regex_search(text, found, constant))
   {
      return missing;
   }

   std::string digits = found.str(1);
   std::erase(digits, '\'');
   return whole_number(digits, base_of(digits)).value_or(missing);
}

CodePage default_page(const std::filesystem::path& engine)
{
   std::filesystem::path path = engine / kDefaultPage;
   return CodePage(json::load(path), path.filename().string());
}

} // namespace jasper::engine_folder
