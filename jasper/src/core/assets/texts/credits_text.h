/// @file
/// The credits: pairs of text assets, "text:CREDITS HEAD 01" and "text:CREDITS NAMES 01".
#pragma once

#include <string>
#include <vector>

#include "documents/document.h"

namespace jasper::credits_text
{

/// What the keys start with when the game doesn't choose another word.
inline constexpr const char* kPrefix = "CREDITS";

/// Lines of names a page shows.
inline constexpr size_t kNamesRows = 4;

struct Page
{
   std::string heading;
   std::string names;   ///< The lines below the heading.

   bool operator==(const Page&) const = default;
};

/// Whether a key belongs to the credits.
bool is_credits_key(const std::string& key, const std::string& prefix = kPrefix);

/// The pages of a manifest, in the order of their numbers.
std::vector<Page> pages_of(const Document& manifest, const std::string& prefix = kPrefix);

/// Replaces the pages of a manifest; the new texts stand where the first old one stood. Belongs inside its edit().
void set_pages(Document& manifest, const std::vector<Page>& pages, const std::string& prefix = kPrefix);

/// Reads pages from a text file: blocks between blank lines, the first line of each its heading.
std::vector<Page> parse(const std::string& source);

/// Writes pages as a text file.
std::string format(const std::vector<Page>& pages);

} // namespace jasper::credits_text
