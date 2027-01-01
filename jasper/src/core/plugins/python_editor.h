/// @file
/// The Python editor and the Python that runs it. Plugins are Python code: what they declare is asked of them, and
/// their own panels open in the Python editor.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

namespace jasper
{

/// The Python program that starts a tool where the packages come from the system (tool_starter.py).
extern const char* const kToolStarterScript;

class PythonEditor
{
public:
   /// The environment variable that names the toolkit's folder.
   static constexpr const char* kVariable = "CAPSULE_TOOLKIT";

   /// Looks for the toolkit: where the environment variable says, then in and beside the folders above some places.
   /// @param places  files or folders, such as the program's, the engine's and the game's
   static PythonEditor find(const std::vector<std::filesystem::path>& places);

   /// The toolkit's folder, or nothing when there is none.
   const std::optional<std::filesystem::path>& folder() const;

   /// The folder of the Python editor's sources, or nothing.
   std::optional<std::filesystem::path> sources() const;

   /// The command that starts one of the Python editor's tools; throws DocumentError when there is no Python editor or
   /// no Python.
   /// @param tool  the tool, such as "capsule-studio" or "plugin-panel"
   std::vector<std::string> tool(const std::string& tool, const std::vector<std::string>& arguments) const;

   /// The command that runs a Python script; throws DocumentError when there is no Python.
   std::vector<std::string> script(const std::filesystem::path& path) const;

private:
   std::optional<std::filesystem::path> folder_;
};

} // namespace jasper
