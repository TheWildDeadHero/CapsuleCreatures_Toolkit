//! The preferences: how the Studio looks and works.

use std::rc::Rc;

use adw::prelude::*;
use studio_core::studio::View;

use crate::onboarding::CHOICES;

/// Opens the preferences over a window. `choose` takes the view the user picks, which counts at once.
pub fn show(view: View, parent: &adw::ApplicationWindow, choose: impl Fn(View) + 'static) {
   let group = adw::PreferencesGroup::builder()
      .title("View")
      .description("What is open stays open, with its unsaved changes.")
      .build();
   let choose = Rc::new(choose);
   let mut first: Option<gtk::CheckButton> = None;

   for choice in &CHOICES {
      let check = gtk::CheckButton::builder()
         .valign(gtk::Align::Center)
         .active(choice.view == view)
         .build();
      check.set_group(first.as_ref());
      let (own, choose) = (choice.view, choose.clone());
      check.connect_toggled(move |check| {
         if check.is_active() {
            choose(own);
         }
      });
      let row = adw::ActionRow::builder()
         .title(choice.name)
         .subtitle(choice.text)
         .activatable_widget(&check)
         .build();
      row.add_prefix(&check);
      group.add(&row);
      first.get_or_insert(check);
   }

   let page = adw::PreferencesPage::builder()
      .title("Appearance")
      .icon_name("preferences-desktop-display-symbolic")
      .build();
   page.add(&group);
   let dialog = adw::PreferencesDialog::builder().title("Preferences").build();
   dialog.add(&page);
   dialog.present(Some(parent));
}
