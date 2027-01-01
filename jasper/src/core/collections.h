/// @file
/// Short forms for going through lists.
#pragma once

#include <algorithm>
#include <functional>
#include <iterator>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>

#include "text.h"

namespace jasper
{

/// What a function or a member gives for every entry of a list.
template <typename List, typename Get>
auto mapped(const List& list, Get get)
{
   using Result = std::remove_cvref_t<decltype(std::invoke(get, *std::begin(list)))>;
   std::vector<Result> found;

   for (const auto& entry : list)
   {
      found.push_back(std::invoke(get, entry));
   }

   return found;
}

/// The entries of a list that pass a test.
template <typename List, typename Test>
auto kept(const List& list, Test test)
{
   std::vector<std::remove_cvref_t<decltype(*std::begin(list))>> found;
   std::ranges::copy_if(list, std::back_inserter(found), test);
   return found;
}

/// The names of some entries with commas between them.
template <typename List, typename Get>
std::string names_joined(const List& list, Get get)
{
   return join(mapped(list, get), ", ");
}

/// Where the first entry that passes a test is, or -1.
template <typename List, typename Test>
int place_of_first(const List& list, Test test)
{
   auto found = std::ranges::find_if(list, test);
   return found != std::end(list) ? static_cast<int>(found - std::begin(list)) : -1;
}

/// Adds the entries of one list to the end of another.
template <typename T, typename List>
void append(std::vector<T>& list, const List& more)
{
   list.insert(list.end(), std::begin(more), std::end(more));
}

/// The texts of a list that another one lacks, in order.
inline std::vector<std::string> without(const std::vector<std::string>& list, const std::vector<std::string>& others)
{
   return kept(list, [&](const std::string& text) { return !contains(others, text); });
}

/// An entry of a list by a number that is not below 0.
template <typename T>
const T& at(const std::vector<T>& list, int number)
{
   return list.at(static_cast<size_t>(number));
}

/// How many entries a list has, as the compilers count.
template <typename List>
int count_of(const List& list)
{
   return static_cast<int>(list.size());
}

} // namespace jasper
