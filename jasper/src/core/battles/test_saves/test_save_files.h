/// @file
/// The test saves kept in a game's "testsaves" folder, and the save images made of them.
#pragma once

#include <filesystem>
#include <memory>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "bytes.h"
#include "scripts/save_shapes.h"

namespace jasper::battle_edits::test_save_files
{

inline constexpr const char* kSchema = "capsule.testsave/1";

std::vector<std::filesystem::path> all(const BattleProject& project);

/// Writes a new test save with an empty bag; throws DocumentError.
std::shared_ptr<Document> create(const BattleProject& project, const std::string& name);

std::shared_ptr<Document> open(const std::filesystem::path& path);

/// Everything that is wrong with a test save.
std::vector<std::string> problems(const Document& save, const BattleProject& project);

/// The image the engine loads; throws DocumentError.
Bytes image(const Document& save, const BattleProject& project);

/// What the game's scripts keep in a save (nothing without scripts); throws DocumentError.
std::vector<SaveShape> script_shapes(const BattleProject& project);

} // namespace jasper::battle_edits::test_save_files
