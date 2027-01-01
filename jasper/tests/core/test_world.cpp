/// @file
/// See test_world.h.
#include "test_world.h"

#include <random>
#include <system_error>

#include "files.h"

namespace jasper::tests
{

namespace
{

constexpr std::string_view kWorld = R"(
{"schema": "capsule.world/1", "id": "test", "behaviors": [{"name": "normal"}, {"name": "water"}],
 "tilesets": {"ground": "ground.json", "extra": "extra.json"}, "maps": {"field": "field.json"}})";

constexpr std::string_view kGround = R"(
{"schema": "capsule.tileset/2", "id": "ground",
 "sheets": [{"name": "s", "palette": ["#ff0000", "#00ff00"], "size": [16, 8],
             "shapes": [{"shape": "rect", "color": 1, "w": 8}, {"shape": "rect", "color": 2, "x": 8, "w": 4}]}],
 "metatiles": [{"name": "red", "tiles": ["s:0", "s:0", "s:0", "s:0"]},
               {"name": "mixed", "tiles": ["s:1", "s:1h", "s:1", null]}]})";

constexpr std::string_view kExtra = R"(
{"schema": "capsule.tileset/2", "id": "extra",
 "sheets": [{"name": "s", "palette": ["#0000ff"], "size": [8, 8], "shapes": [{"shape": "rect", "color": 1}]}],
 "metatiles": [{"name": "blue", "tiles": ["s:0", null, null, "s:0"]}]})";

constexpr std::string_view kField = R"(
{"schema": "capsule.map/2", "id": "field", "tilesets": ["ground"],
 "layers": [{"bg": 3, "priority": 3}, {"bg": 1, "priority": 1}], "metatiles": [], "chunks": [],
 "border": {"size": [1, 1], "layers": [[null], [null]]}})";

} // namespace

TestWorld::TestWorld() :
   // The real folder, as a file panel gives it: on Haiku the temporary folder is a link.
   folder_(std::filesystem::canonical(std::filesystem::temp_directory_path()) /
           ("jasper-test-" + std::to_string(std::random_device()())))
{
   write("world.json", kWorld);
   write("ground.json", kGround);
   write("extra.json", kExtra);
   write("field.json", kField);
}

TestWorld::~TestWorld()
{
   std::error_code ignored;
   std::filesystem::remove_all(folder_, ignored);
}

std::filesystem::path TestWorld::path(const std::string& file) const
{
   return folder_ / file;
}

std::filesystem::path TestWorld::world() const
{
   return path("world.json");
}

void TestWorld::write(const std::string& file, std::string_view text) const
{
   write_text_file(path(file), text);
}

} // namespace jasper::tests
