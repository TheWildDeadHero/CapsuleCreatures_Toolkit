extension Node
{
   /// The entry of a drop-down list that stands for nothing.
   static let NO_CHOICE = "(none)"

   /// A drop-down list of names with an entry for none of them. A name that isn't among them is shown all the same.
   static func choice(_ label: String, _ names: [String], _ chosen: String?, none: String,
                      _ select: @escaping (String?) -> Void) -> Node
   {
      let strange = chosen.flatMap { names.contains($0) ? nil : $0 }.map { [$0] } ?? []
      let options = [none] + names + strange
      let position = chosen.flatMap(options.firstIndex) ?? 0
      return Node(.choice(Choice(label: label, options: options, selected: position) {
         select($0 == 0 ? nil : options[$0])
      }))
   }
}

extension BattlePanel
{
   /// Asks which of some names to take; nil when cancelled or when there is none.
   func ask(_ title: String, _ label: String, among names: [String]) -> String?
   {
      guard var picked = names.first else
      {
         return nil
      }

      let form = FormPanel { form in
         .choice(label, names, picked) {
            picked = $0
            form.refresh()
         }
      }
      return host.show_form(title, form, action: "OK") ? picked : nil
   }
}
