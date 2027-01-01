/// @file
/// Reading and writing whole files, with problems reported as FileError.
#pragma once

#include <cstdint>
#include <filesystem>
#include <map>
#include <string>
#include <string_view>
#include <vector>

namespace jasper
{

/// What the editor has of files with unsaved changes, by their full paths: while one of these exists, this thread reads
/// them instead of what is on the disk.
class UnsavedFiles
{
public:
   using Texts = std::map<std::filesystem::path, std::string>;

   explicit UnsavedFiles(Texts texts);
   ~UnsavedFiles();
   UnsavedFiles(const UnsavedFiles&) = delete;
   UnsavedFiles& operator=(const UnsavedFiles&) = delete;

private:
   Texts texts_;
   const Texts* before_;
};

/// A file's text.
std::string read_text_file(const std::filesystem::path& path);

/// A file's bytes.
std::vector<uint8_t> read_file(const std::filesystem::path& path);

/// Writes a file through a temporary one beside it; missing folders are created.
void write_text_file(const std::filesystem::path& path, std::string_view text);

/// Writes a file directly.
void write_file(const std::filesystem::path& path, const std::vector<uint8_t>& bytes);

/// Copies a file; missing folders are created.
void copy_whole_file(const std::filesystem::path& from, const std::filesystem::path& to);

/// Whether there is a file or folder at a path that can be reached.
bool is_there(const std::filesystem::path& path);

/// A file as a manifest in a folder names it: from the folder, with "/" between the parts.
std::string relative_path(const std::filesystem::path& file, const std::filesystem::path& folder);

/// A path from the file system's root, without "." and "..".
std::filesystem::path full_path(const std::filesystem::path& path);

/// The same with every link followed, so two spellings of one place compare equal. The end of the path may be missing.
std::filesystem::path real_path(const std::filesystem::path& path);

} // namespace jasper
