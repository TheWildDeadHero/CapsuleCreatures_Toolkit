/// @file
/// See follower.h.
#include "battles/follower.h"

namespace jasper::battle_edits
{

Follower::Follower(std::string old, NewName name) : old_(std::move(old)), name_(std::move(name))
{
}

const std::string& Follower::old() const
{
   return old_;
}

const NewName& Follower::name() const
{
   return name_;
}

const std::string& Follower::now() const
{
   return name_ ? *name_ : old_;
}

void Follower::follow(json::Object* holder, std::string_view key, const std::string& label)
{
   if (holder == nullptr || !holder->get(key).is(old_))
   {
      return;
   }

   found.push_back(label);

   if (name_)
   {
      holder->set(key, *name_);
   }
}

void Follower::follow_list(json::Object* holder, std::string_view key, const std::string& label)
{
   const json::Array* list = holder != nullptr ? holder->array(key) : nullptr;

   for (size_t i = 0; list != nullptr && i < list->size(); i++)
   {
      if ((*list)[i].is(old_))
      {
         found.push_back(label);

         if (name_)
         {
            json::Array* live = holder->edit_array(key);
            live->edit(i) = *name_;
            list = live;
         }
      }
   }
}

} // namespace jasper::battle_edits
