// post_creation_notice_window.rs
//
// Copyright 2026 Martin Pobaschnig
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.
//
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::backend::backend_impl::PostCreationNotice;
use crate::config::APP_ID;

use adw::subclass::prelude::*;
use gtk::{self, CompositeTemplate, gio, glib, glib::clone, prelude::*};

mod imp {
    use super::*;
    use gtk::gio::Settings;

    #[derive(Debug, CompositeTemplate)]
    #[template(resource = "/io/github/mpobaschnig/Vaults/post_creation_notice_window.ui")]
    pub struct PostCreationNoticeWindow {
        #[template_child]
        pub status_page: TemplateChild<adw::StatusPage>,
        #[template_child]
        pub dont_show_again_switch_row: TemplateChild<adw::SwitchRow>,

        pub settings: Settings,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PostCreationNoticeWindow {
        const NAME: &'static str = "PostCreationNoticeWindow";
        type ParentType = adw::Dialog;
        type Type = super::PostCreationNoticeWindow;

        fn new() -> Self {
            Self {
                status_page: TemplateChild::default(),
                dont_show_again_switch_row: TemplateChild::default(),
                settings: Settings::new(APP_ID),
            }
        }

        fn class_init(klass: &mut Self::Class) {
            Self::bind_template(klass);
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for PostCreationNoticeWindow {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.imp()
                .dont_show_again_switch_row
                .set_active(!self.settings.boolean("show-post-creation-notice"));
            obj.setup_signals();
        }
    }
    impl WidgetImpl for PostCreationNoticeWindow {}
    impl WindowImpl for PostCreationNoticeWindow {}
    impl AdwDialogImpl for PostCreationNoticeWindow {}
}

glib::wrapper! {
    pub struct PostCreationNoticeWindow(ObjectSubclass<imp::PostCreationNoticeWindow>)
        @extends gtk::Widget, adw::Dialog, adw::Window, gtk::Window,
        @implements gio::ActionMap, gio::ActionGroup, gtk::Accessible, gtk::Native, gtk::Root, gtk::ShortcutManager, gtk::Buildable, gtk::ConstraintTarget;
}

impl PostCreationNoticeWindow {
    /// Creates a notice window containing backend-provided guidance.
    ///
    /// # Arguments
    /// * `notice` - The localized title and body to display.
    ///
    /// # Returns
    /// A window displaying the supplied notice.
    pub fn new(notice: PostCreationNotice) -> Self {
        let dialog: Self = glib::Object::builder().build();
        dialog.imp().status_page.set_title(&notice.title);
        dialog.imp().status_page.set_description(Some(&notice.body));
        dialog.add_css_class("flat");
        dialog
    }

    fn setup_signals(&self) {
        self.imp()
            .dont_show_again_switch_row
            .connect_active_notify(clone!(
                #[weak(rename_to = obj)]
                self,
                move |_| {
                    obj.imp()
                        .settings
                        .set_boolean(
                            "show-post-creation-notice",
                            !obj.imp().dont_show_again_switch_row.is_active(),
                        )
                        .expect("Failed to set show-post-creation-notice setting.");
                }
            ));
    }
}

#[cfg(test)]
mod tests {
    use super::PostCreationNoticeWindow;
    use crate::backend::backend_impl::PostCreationNotice;
    use crate::config::APP_ID;
    use crate::test_utils;
    use adw::subclass::prelude::ObjectSubclassIsExt;
    use gtk::gio::Settings;
    use gtk::gio::prelude::SettingsExt;

    #[gtk::test]
    fn displays_backend_provided_title_and_body() {
        test_utils::init_gtk();
        let window = PostCreationNoticeWindow::new(PostCreationNotice {
            title: "Notice title".to_string(),
            body: "Notice body".to_string(),
        });

        assert_eq!(window.imp().status_page.title(), "Notice title");
        assert_eq!(
            window.imp().status_page.description().as_deref(),
            Some("Notice body")
        );
    }

    #[gtk::test]
    fn dont_show_again_preference_is_loaded_by_next_window() {
        test_utils::init_gtk();
        let settings = Settings::new(APP_ID);
        let previous_value = settings.boolean("show-post-creation-notice");
        settings
            .set_boolean("show-post-creation-notice", true)
            .expect("setting should be writable");

        let notice = PostCreationNotice {
            title: "Notice title".to_string(),
            body: "Notice body".to_string(),
        };
        let first_window = PostCreationNoticeWindow::new(notice.clone());
        first_window
            .imp()
            .dont_show_again_switch_row
            .set_active(true);
        assert!(!settings.boolean("show-post-creation-notice"));

        let next_window = PostCreationNoticeWindow::new(notice);
        assert!(next_window.imp().dont_show_again_switch_row.is_active());

        settings
            .set_boolean("show-post-creation-notice", previous_value)
            .expect("setting should be restorable");
    }
}
