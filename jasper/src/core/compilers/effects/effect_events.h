/// @file
/// Counts the events a program can make between two pauses.
#pragma once

#include <optional>

namespace jasper::effects
{

/// The most events of a piece of logic, by where its pauses are. Nothing stands for a way that doesn't exist.
struct EventCount
{
   std::optional<int> through = 0;    ///< From its start to its end without a pause.
   std::optional<int> first = {};     ///< From its start to the first pause.
   std::optional<int> inner = {};     ///< Between two pauses.
   std::optional<int> last = {};      ///< From the last pause to its end.

   /// A pause by itself.
   static EventCount pause();

   /// The most events without a pause.
   int worst() const;

   /// One piece, then another.
   EventCount then(const EventCount& other) const;

   /// One piece or another.
   EventCount either(const EventCount& other) const;

   /// Up to a number of rounds.
   EventCount times(int count) const;
};

} // namespace jasper::effects
