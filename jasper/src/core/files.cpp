/// @file
/// See files.h.
#include "files.h"

#include <cerrno>
#include <cstring>
#include <fstream>
#include <iterator>
#include <system_error>

#include "errors.h"
#include "text.h"

namespace jasper
{

namespace
{

/// The unsaved files read now, or null.
thread_local const UnsavedFiles::Texts* unsaved_texts = nullptr;

/// What the editor has of a file, or null.
const std::string* unsaved_text(const std::filesystem::path& path)
{
   if (unsaved_texts == nullptr || unsaved_texts->empty())
   {
      return nullptr;
   }

   auto found = unsaved_texts->find(full_path(path));
   return found != unsaved_texts->end() ? &found->second : nullptr;
}

[[noreturn]] void fail(const std::filesystem::path& path, std::string_view problem)
{
   throw FileError(message(path.string(), ": ", problem));
}

template <typename Container>
Container read_all(const std::filesystem::path& path)
{
   std::error_code problem;

   // A folder opens like a file on some systems and then reads as nothing.
   if (std::filesystem::is_directory(path, problem))
   {
      fail(path, std::strerror(EISDIR));
   }

   errno = 0;
   std::ifstream file(path, std::ios::binary);

   if (!file)
   {
      fail(path, std::strerror(errno != 0 ? errno : EIO));
   }

   Container content{std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>()};

   if (file.bad())
   {
      fail(path, std::strerror(EIO));
   }

   return content;
}

void write_all(const std::filesystem::path& path, const char* data, size_t size)
{
   errno = 0;
   std::ofstream file(path, std::ios::binary | std::ios::trunc);
   file.write(data, static_cast<std::streamsize>(size));
   file.close();

   if (!file)
   {
      fail(path, std::strerror(errno != 0 ? errno : EIO));
   }
}

} // namespace

UnsavedFiles::UnsavedFiles(Texts texts) : texts_(std::move(texts)), before_(unsaved_texts)
{
   unsaved_texts = &texts_;
}

UnsavedFiles::~UnsavedFiles()
{
   unsaved_texts = before_;
}

std::string read_text_file(const std::filesystem::path& path)
{
   if (const std::string* text = unsaved_text(path))
   {
      return *text;
   }

   return read_all<std::string>(path);
}

std::vector<uint8_t> read_file(const std::filesystem::path& path)
{
   return read_all<std::vector<uint8_t>>(path);
}

void write_text_file(const std::filesystem::path& path, std::string_view text)
{
   std::error_code problem;
   std::filesystem::create_directories(full_path(path).parent_path(), problem);

   if (problem)
   {
      fail(path, problem.message());
   }

   std::filesystem::path temporary = path;
   temporary += ".tmp";
   write_all(temporary, text.data(), text.size());
   std::filesystem::rename(temporary, path, problem);

   if (problem)
   {
      fail(path, problem.message());
   }
}

void write_file(const std::filesystem::path& path, const std::vector<uint8_t>& bytes)
{
   write_all(path, reinterpret_cast<const char*>(bytes.data()), bytes.size());
}

void copy_whole_file(const std::filesystem::path& from, const std::filesystem::path& to)
{
   std::error_code problem;
   std::filesystem::create_directories(full_path(to).parent_path(), problem);

   if (!problem)
   {
      std::filesystem::copy_file(from, to, std::filesystem::copy_options::overwrite_existing, problem);
   }

   if (problem)
   {
      fail(to, problem.message());
   }
}

bool is_there(const std::filesystem::path& path)
{
   std::error_code unreadable;
   return unsaved_text(path) != nullptr || std::filesystem::exists(path, unreadable);
}

std::string relative_path(const std::filesystem::path& file, const std::filesystem::path& folder)
{
   return full_path(file).lexically_relative(full_path(folder)).generic_string();
}

std::filesystem::path full_path(const std::filesystem::path& path)
{
   std::error_code problem;
   std::filesystem::path full = std::filesystem::absolute(path, problem).lexically_normal();

   // An empty path names nothing.
   if (problem)
   {
      fail(path, problem.message());
   }


   // A path that ends in a separator names the folder before it.
   return full.has_filename() || !full.has_relative_path() ? full : full.parent_path();
}

std::filesystem::path real_path(const std::filesystem::path& path)
{
   std::error_code unreadable;
   std::filesystem::path real = std::filesystem::weakly_canonical(full_path(path), unreadable);
   return unreadable ? full_path(path) : full_path(real);
}

} // namespace jasper
