/// @file
/// See python_editor.h.
#include "plugins/python_editor.h"

#include <algorithm>
#include <array>
#include <cstdlib>

#include "collections.h"
#include "errors.h"
#include "files.h"
#include "programs/programs.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kLauncher = "toolkit/env.py";
constexpr const char* kSources = "editor";
constexpr const char* kPackage = "editor/capsule_studio/__init__.py";

/// The toolkit's folder beside the engine: inside the CapsuleCreatures repository, and on its own.
constexpr std::array<const char*, 2> kNames = {"toolkit", "CapsuleCreatures_Toolkit"};

/// The Python of the Python editor's own environment, and the variable that puts that environment elsewhere.
constexpr const char* kOwnPython = "bin/python";
constexpr const char* kOwnEnvironment = ".venv";
constexpr const char* kEnvironmentVariable = "CAPSULE_STUDIO_VENV";

/// Haiku has no wheels for the toolkit's launcher to install; the system's Python has the packages there.
#ifdef __HAIKU__
constexpr bool kSystemHasPackages = true;
#else
constexpr bool kSystemHasPackages = false;
#endif

std::filesystem::path named_by(const char* variable)
{
   const char* value = std::getenv(variable);
   return value != nullptr ? value : "";
}

bool is_toolkit(const std::filesystem::path& place)
{
   return is_there(place / kPackage) && is_there(place / kLauncher);
}

std::string python()
{
   std::optional<std::string> found = programs::find("python3");

   if (!found)
   {
      found = programs::find("python");
   }

   if (!found)
   {
      throw DocumentError("Python 3.10 or later is needed to run plugins");
   }

   return *found;
}

} // namespace

PythonEditor PythonEditor::find(const std::vector<std::filesystem::path>& places)
{
   std::vector<std::filesystem::path> candidates;

   if (std::filesystem::path named = named_by(kVariable); !named.empty())
   {
      candidates.push_back(named);
   }

   for (const std::filesystem::path& place : places)
   {
      if (place.empty())
      {
         continue;
      }

      std::filesystem::path folder = full_path(place);

      for (bool is_root = false; !is_root; folder = folder.parent_path())
      {
         candidates.push_back(folder);
         append(candidates, mapped(kNames, [&](const char* name) { return folder / name; }));
         is_root = !folder.has_relative_path();
      }
   }

   PythonEditor made;

   if (auto found = std::ranges::find_if(candidates, is_toolkit); found != candidates.end())
   {
      made.folder_ = *found;
   }

   return made;
}

const std::optional<std::filesystem::path>& PythonEditor::folder() const
{
   return folder_;
}

std::optional<std::filesystem::path> PythonEditor::sources() const
{
   return folder_ ? std::optional(*folder_ / kSources) : std::nullopt;
}

std::vector<std::string> PythonEditor::tool(const std::string& tool, const std::vector<std::string>& arguments) const
{
   if (!folder_)
   {
      throw DocumentError(message("The Python editor was not found: put it beside this program, or set ", kVariable,
                                  " to its folder."));
   }

   std::vector<std::string> command = {python()};
   append(command, kSystemHasPackages
                      ? std::vector<std::string>{"-c", kToolStarterScript, folder_->string(), tool}
                      : std::vector<std::string>{(*folder_ / kLauncher).string(), "run", tool});
   append(command, arguments);
   return command;
}

std::vector<std::string> PythonEditor::script(const std::filesystem::path& path) const
{
   if (folder_)
   {
      // The editor's own environment has the packages it needs, once it has run.
      std::filesystem::path named = named_by(kEnvironmentVariable);
      std::filesystem::path own = (named.empty() ? *folder_ / kOwnEnvironment : named) / kOwnPython;

      if (is_there(own))
      {
         return {own.string(), path.string()};
      }
   }

   return {python(), path.string()};
}

} // namespace jasper
