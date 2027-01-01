extension BattlePanel
{
   /// Asks for one of some names; nil when cancelled or left empty.
   /// - Parameter takes_others: whether a name that is none of them may be typed.
   func ask_pick(_ title: String, _ label: String, _ names: [String], takes_others: Bool = false) -> String?
   {
      var picked = names.first ?? ""

      let form = FormPanel { form in
         let take = { (name: String) in
            picked = name
            form.refresh()
         }
         return takes_others ? .text(label, picked, names: names, take) : .choice(label, names, picked, take)
      }

      guard host.show_form(title, form, action: "OK"), !picked.trimmed.isEmpty else
      {
         return nil
      }

      return picked.trimmed
   }
}
