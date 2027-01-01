/// @file
/// A small world in a folder of its own: two tilesets of plain shapes and one map.
#pragma once

#include <filesystem>
#include <string>
#include <string_view>

namespace jasper::tests
{

/// The world's files; its folder is removed with it.
class TestWorld
{
public:
   TestWorld();
   TestWorld(const TestWorld&) = delete;
   TestWorld& operator=(const TestWorld&) = delete;
   ~TestWorld();

   std::filesystem::path path(const std::string& file) const;
   std::filesystem::path world() const;
   void write(const std::string& file, std::string_view text) const;

private:
   std::filesystem::path folder_;
};

} // namespace jasper::tests
