// window.rs
//
// Copyright 2021 Martin Pobaschnig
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

use crate::backend::BackendError;
use crate::backend::backend_impl::{BackendImpl, PostCreationNotice};
use crate::backend::cryfs::CryFs;
use crate::config::APP_ID;
use crate::ui::pages::*;
use crate::ui::window::glib::GString;
use crate::ui::{
    AddNewVaultWindow, ImportVaultDialog, MissingLibsWindow, PostCreationNoticeWindow,
};
use crate::{application::VApplication, user_config_manager::UserConfigManager, vault::*};

use adw::prelude::AdwDialogExt;
use adw::subclass::prelude::*;
use gettextrs::gettext;
use glib::clone;
use gtk::gio::ListStore;
use gtk::glib::closure_local;
use gtk::glib::{BindingFlags, Properties};
use gtk::{self, prelude::*};
use gtk::{CompositeTemplate, gio, glib};
use gtk_macros::action;

use std::cell::RefCell;

#[derive(PartialEq, Debug)]
pub enum View {
    Search,
    Start,
    Vaults,
}

enum CreationMessage {
    Finished(Option<PostCreationNotice>),
    Error(BackendError),
}

fn creation_message(
    result: Result<(), BackendError>,
    backend: &dyn BackendImpl,
) -> CreationMessage {
    match result {
        Ok(()) => CreationMessage::Finished(backend.post_creation_notice()),
        Err(error) => CreationMessage::Error(error),
    }
}

mod imp {
    use super::*;
    use gtk::gio::Settings;

    #[derive(Debug, CompositeTemplate, Properties)]
    #[properties(wrapper_type = super::ApplicationWindow)]
    #[template(resource = "/io/github/mpobaschnig/Vaults/window.ui")]
    pub struct ApplicationWindow {
        #[template_child]
        pub window_stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub start_page_status_page: TemplateChild<adw::StatusPage>,
        #[template_child]
        pub vaults_list_box: TemplateChild<gtk::ListBox>,
        #[template_child]
        pub search_vaults_list_box: TemplateChild<gtk::ListBox>,
        #[template_child]
        pub headerbar: TemplateChild<adw::HeaderBar>,
        #[template_child]
        pub search_bar: TemplateChild<gtk::SearchBar>,
        #[template_child]
        pub search_entry: TemplateChild<gtk::SearchEntry>,
        #[template_child]
        pub search_toggle_button: TemplateChild<gtk::ToggleButton>,
        #[template_child]
        pub search_stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub add_menu_button: TemplateChild<gtk::MenuButton>,
        #[template_child]
        pub select_toggle_button: TemplateChild<gtk::ToggleButton>,
        #[template_child]
        pub remove_button: TemplateChild<gtk::Button>,

        pub list_store: ListStore,
        pub search_list_store: ListStore,

        pub search_results: RefCell<u32>,

        pub post_creation_notice_dialog: RefCell<Option<PostCreationNoticeWindow>>,

        #[property(name = "is-selected", default = false, get = |_| { *self.is_selected.borrow() }, set
        )]
        pub is_selected: RefCell<bool>,

        pub settings: Settings,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ApplicationWindow {
        const NAME: &'static str = "ApplicationWindow";
        type Type = super::ApplicationWindow;
        type ParentType = adw::ApplicationWindow;

        fn new() -> Self {
            Self {
                window_stack: TemplateChild::default(),
                start_page_status_page: TemplateChild::default(),
                vaults_list_box: TemplateChild::default(),
                search_vaults_list_box: TemplateChild::default(),
                headerbar: TemplateChild::default(),
                search_bar: TemplateChild::default(),
                search_entry: TemplateChild::default(),
                search_toggle_button: TemplateChild::default(),
                search_stack: TemplateChild::default(),
                list_store: ListStore::new::<gtk::Widget>(),
                search_list_store: ListStore::new::<gtk::Widget>(),
                search_results: RefCell::new(0),
                post_creation_notice_dialog: RefCell::new(None),
                add_menu_button: TemplateChild::default(),
                select_toggle_button: TemplateChild::default(),
                remove_button: TemplateChild::default(),
                is_selected: RefCell::new(false),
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

    #[glib::derived_properties]
    impl ObjectImpl for ApplicationWindow {
        fn constructed(&self) {
            let obj = self.obj();
            self.parent_constructed();

            obj.setup_gactions();
            obj.setup_signals();
        }
    }

    impl WidgetImpl for ApplicationWindow {}
    impl WindowImpl for ApplicationWindow {}

    impl ApplicationWindowImpl for ApplicationWindow {}
    impl AdwApplicationWindowImpl for ApplicationWindow {}
}

glib::wrapper! {
    pub struct ApplicationWindow(ObjectSubclass<imp::ApplicationWindow>)
        @extends gtk::Widget, gtk::Window, gtk::ApplicationWindow, adw::ApplicationWindow,
        @implements gio::ActionMap, gio::ActionGroup, gtk::Accessible, gtk::Native, gtk::Root, gtk::ShortcutManager, gtk::Buildable, gtk::ConstraintTarget;
}

impl ApplicationWindow {
    pub fn new(app: &VApplication) -> Self {
        let object: Self = glib::Object::new();
        object.set_application(Some(app));

        gtk::Window::set_default_icon_name(APP_ID);

        if !UserConfigManager::instance().get_map().is_empty() {
            object.set_view(View::Vaults);
        } else {
            object.set_view(View::Start);
        }

        object.setup_window();
        object.setup_search_page();
        object.setup_start_page();
        object.setup_vaults_page();

        let builder = gtk::Builder::from_resource("/io/github/mpobaschnig/Vaults/shortcuts.ui");
        gtk_macros::get_widget!(builder, gtk::ShortcutsWindow, shortcuts);
        object.set_help_overlay(Some(&shortcuts));

        object.maybe_show_missing_libs_window();

        object
    }

    fn setup_window(&self) {
        self.imp().search_toggle_button.connect_toggled(clone!(
            #[weak(rename_to = obj)]
            self,
            move |button| {
                obj.imp().search_bar.set_search_mode(button.is_active());
            }
        ));

        self.imp().add_menu_button.set_sensitive(true);
    }

    fn setup_search_page(&self) {
        self.imp()
            .search_vaults_list_box
            .bind_model(Some(&self.imp().search_list_store), |obj| {
                obj.clone().downcast::<gtk::Widget>().unwrap()
            });

        self.imp().search_stack.set_visible_child_name("start");

        self.imp().search_entry.connect_search_changed(clone!(
            #[weak(rename_to = obj)]
            self,
            move |_| {
                if obj.get_view().as_deref() != Some("search") {
                    obj.set_view(View::Search);
                }

                obj.search();
            }
        ));
    }

    fn search(&self) {
        let text = self.imp().search_entry.text();

        *self.imp().search_results.borrow_mut() = 0;
        let mut found = false;
        let map = UserConfigManager::instance().get_map();
        for (k, v) in &map {
            let k_search = &v.name.to_lowercase();

            if k_search.contains(&text.to_string().to_lowercase()) {
                if !found {
                    self.imp().search_list_store.remove_all();
                    found = true;
                }

                let vault = Vault::new(
                    k.clone(),
                    v.name.to_owned(),
                    v.backend.clone(),
                    v.encrypted_data_directory.to_owned(),
                    v.mount_directory.to_owned(),
                    v.session_lock,
                );

                let row = VaultsPageRow::new(vault);
                self.search_row_connect_signals(&row);

                self.imp().search_list_store.insert_sorted(&row, |v1, v2| {
                    let row1 = v1.downcast_ref::<VaultsPageRow>().unwrap();
                    let name1 = row1.get_name();
                    let row2 = v2.downcast_ref::<VaultsPageRow>().unwrap();
                    let name2 = row2.get_name();
                    name1.cmp(&name2)
                });

                *self.imp().search_results.borrow_mut() += 1;
            }
        }

        if map.is_empty() {
            self.imp().search_stack.set_visible_child_name("start");
            return;
        }

        if found {
            self.imp().search_stack.set_visible_child_name("results");
        } else {
            self.imp().search_stack.set_visible_child_name("no-results");
        }
    }

    fn setup_start_page(&self) {
        self.imp()
            .start_page_status_page
            .set_icon_name(Some(APP_ID));

        self.imp()
            .start_page_status_page
            .set_description(Some(&gettext("Add or import a Vault.")));
    }

    fn setup_vaults_page(&self) {
        UserConfigManager::instance().connect_refresh(clone!(
            #[weak(rename_to = obj)]
            self,
            move |map_is_empty| {
                obj.refresh_view(map_is_empty);
            }
        ));

        self.imp()
            .vaults_list_box
            .bind_model(Some(&self.imp().list_store), |obj| {
                obj.clone().downcast::<gtk::Widget>().unwrap()
            });

        self.fill_list_store();
    }

    fn setup_gactions(&self) {
        action!(
            self,
            "search",
            clone!(
                #[weak(rename_to = obj)]
                self,
                move |_, _| {
                    if obj.imp().search_toggle_button.is_sensitive() {
                        obj.imp()
                            .search_toggle_button
                            .set_active(!obj.imp().search_toggle_button.is_active());
                    }
                }
            )
        );

        action!(
            self,
            "escape",
            clone!(
                #[weak(rename_to = obj)]
                self,
                move |_, _| {
                    obj.imp().search_toggle_button.set_active(false);
                }
            )
        );

        action!(
            self,
            "refresh",
            clone!(
                #[weak(rename_to = obj)]
                self,
                move |_, _| {
                    obj.refresh_clicked();
                }
            )
        );

        action!(
            self,
            "add_new_vault",
            clone!(
                #[weak(rename_to = obj)]
                self,
                move |_, _| {
                    obj.add_new_vault_clicked();
                }
            )
        );

        action!(
            self,
            "import_vault",
            clone!(
                #[weak(rename_to = obj)]
                self,
                move |_, _| {
                    obj.import_vault_clicked();
                }
            )
        );
    }

    fn setup_signals(&self) {
        UserConfigManager::instance()
            .bind_property(
                "has-vaults",
                &self.imp().search_toggle_button.get(),
                "sensitive",
            )
            .flags(BindingFlags::SYNC_CREATE)
            .build();

        UserConfigManager::instance()
            .bind_property(
                "has-vaults",
                &self.imp().select_toggle_button.get(),
                "sensitive",
            )
            .flags(BindingFlags::SYNC_CREATE)
            .build();

        UserConfigManager::instance().connect_has_vaults_notify(clone!(
            #[weak(rename_to = obj)]
            self,
            move |user_config_manager| {
                if !user_config_manager.has_vaults() {
                    obj.set_is_selected(false);
                    obj.imp().search_toggle_button.set_active(false);
                }
            }
        ));

        self.imp()
            .select_toggle_button
            .bind_property("active", self, "is-selected")
            .bidirectional()
            .build();

        self.bind_property("is-selected", &self.imp().remove_button.get(), "visible")
            .build();

        self.bind_property("is-selected", &self.imp().add_menu_button.get(), "visible")
            .flags(BindingFlags::INVERT_BOOLEAN)
            .build();

        self.imp().remove_button.connect_clicked(clone!(
            #[weak(rename_to = obj)]
            self,
            move |_| {
                if obj.get_view().as_deref() == Some("vaults") {
                    for row in obj.imp().list_store.into_iter() {
                        let vault_row = row.unwrap();
                        let vault_row = vault_row.downcast_ref::<VaultsPageRow>().unwrap();
                        if vault_row.selected() {
                            let vault = vault_row.get_vault();
                            UserConfigManager::instance().remove_vault(vault.get_uuid());
                        }
                    }
                    obj.refresh_model();
                } else if obj.get_view().as_deref() == Some("search") {
                    for row in obj.imp().search_list_store.into_iter() {
                        let vault_row = row.unwrap();
                        let vault_row = vault_row.downcast_ref::<VaultsPageRow>().unwrap();
                        if vault_row.selected() {
                            let vault = vault_row.get_vault();
                            UserConfigManager::instance().remove_vault(vault.get_uuid());
                        }
                    }
                    obj.search();
                }
            }
        ));
    }

    fn maybe_show_missing_libs_window(&self) {
        if let Ok(available) = CryFs::default().is_available()
            && available
        {
            return;
        }

        if !self.imp().settings.boolean("show-missing-libs-window") {
            return;
        }

        let dialog = MissingLibsWindow::new();

        if let Some(app) = gio::Application::default()
            && let Some(vapp) = app.downcast_ref::<VApplication>()
            && let Some(window) = vapp.active_window()
        {
            AdwDialogExt::present(&dialog, Some(&window));
        }
    }

    fn fill_list_store(&self) {
        let map = UserConfigManager::instance().get_map();
        for (k, v) in map.iter() {
            let vault = Vault::new(
                k.clone(),
                v.name.to_owned(),
                v.backend.clone(),
                v.encrypted_data_directory.to_owned(),
                v.mount_directory.to_owned(),
                v.session_lock,
            );

            let row = VaultsPageRow::new(vault);
            self.row_connect_signals(&row);

            self.imp().list_store.insert_sorted(&row, |v1, v2| {
                let row1 = v1.downcast_ref::<VaultsPageRow>().unwrap();
                let name1 = row1.get_name();
                let row2 = v2.downcast_ref::<VaultsPageRow>().unwrap();
                let name2 = row2.get_name();
                name1.cmp(&name2)
            });
        }
    }

    pub fn search_row_connect_signals(&self, row: &VaultsPageRow) {
        row.connect_remove(clone!(
            #[weak(rename_to = obj)]
            self,
            #[weak]
            row,
            move || {
                let obj_ = imp::ApplicationWindow::from_obj(&obj);
                let index = obj_.search_list_store.find(&row);
                if let Some(index) = index {
                    obj_.search_list_store.remove(index);

                    *obj_.search_results.borrow_mut() -= 1;

                    if *obj_.search_results.borrow_mut() == 0 {
                        if UserConfigManager::instance().get_map().is_empty() {
                            obj_.search_stack.set_visible_child_name("start");
                            obj_.search_entry.set_text("");
                            return;
                        }
                        if obj.get_view().as_deref() != Some("search") {
                            obj.set_view(View::Search);
                        }
                        obj_.search_stack.set_visible_child_name("no-results");
                    }
                } else {
                    log::error!("Vault not initialised!");
                }
            }
        ));

        self.bind_property(
            "is-selected",
            &row.imp().select_vault_button.get(),
            "visible",
        )
        .sync_create()
        .build();
    }

    pub fn row_connect_signals(&self, row: &VaultsPageRow) {
        row.connect_remove(clone!(
            #[weak(rename_to = obj)]
            self,
            #[weak]
            row,
            move || {
                let index = obj.imp().list_store.find(&row);
                if let Some(index) = index {
                    obj.imp().list_store.remove(index);
                    if UserConfigManager::instance().get_map().is_empty() {
                        obj.imp().search_entry.set_text("");
                    }
                } else {
                    log::error!("Vault not initialised!");
                }
            }
        ));

        self.bind_property(
            "is-selected",
            &row.imp().select_vault_button.get(),
            "visible",
        )
        .sync_create()
        .build();
    }

    pub fn refresh_view(&self, map_is_empty: bool) {
        if self.imp().search_toggle_button.is_active() {
            return;
        }

        if map_is_empty {
            self.set_view(View::Start);
        } else {
            self.set_view(View::Vaults);
        }
    }

    pub fn refresh_new(&self) {
        if UserConfigManager::instance().get_map().is_empty() {
            self.set_view(View::Start);
        } else {
            self.set_view(View::Vaults);
        }
    }

    pub fn clear(&self) {
        self.imp().list_store.remove_all();
    }

    fn add_new_vault_clicked(&self) {
        let dialog = AddNewVaultWindow::new();

        dialog.connect_closure(
            "add",
            false,
            closure_local!(
                #[strong(rename_to = obj)]
                self,
                move |dialog: AddNewVaultWindow| {
                    let vault = dialog.get_vault();
                    let password = dialog.get_password();

                    let (sender, receiver) = async_channel::unbounded();
                    let vault_config = vault.config().clone();
                    let vault_name = vault.name().to_string();
                    let vault = vault.clone();
                    glib::spawn_future_local(clone!(
                        #[strong]
                        obj,
                        async move {
                            while let Ok(message) = receiver.recv().await {
                                match message {
                                    CreationMessage::Finished(notice) => {
                                        UserConfigManager::instance().add_vault(vault.clone());
                                        obj.refresh_model();
                                        obj.set_view(View::Vaults);
                                        obj.present_post_creation_notice(notice);
                                    }
                                    CreationMessage::Error(e) => {
                                        log::error!("Could not init vault: {}", e);
                                        let vault_name = vault_name.clone();
                                        glib::MainContext::default().spawn_local(async move {
                                            let window = gio::Application::default()
                                                .unwrap()
                                                .downcast_ref::<VApplication>()
                                                .unwrap()
                                                .active_window()
                                                .unwrap()
                                                .clone();
                                            let info_dialog = gtk::AlertDialog::builder()
                                                .message(&vault_name)
                                                .detail(format!("{}", e))
                                                .modal(true)
                                                .build();

                                            info_dialog.show(Some(&window));
                                        });
                                    }
                                }
                            }
                        }
                    ));

                    std::thread::spawn(move || {
                        let message = creation_message(
                            vault_config.backend.init(&vault_config, &password),
                            vault_config.backend.as_ref(),
                        );
                        gio::spawn_blocking(move || {
                            sender
                                .send_blocking(message)
                                .expect("Channel needs to be open");
                        });
                    });

                    AdwDialogExt::close(&dialog);
                }
            ),
        );

        dialog.connect_closure(
            "close",
            false,
            closure_local!(move |dialog: AddNewVaultWindow| {
                AdwDialogExt::close(&dialog);
            }),
        );

        let window = gio::Application::default()
            .unwrap()
            .downcast_ref::<VApplication>()
            .unwrap()
            .active_window()
            .unwrap()
            .clone();

        AdwDialogExt::present(&dialog, Some(&window));
    }

    fn import_vault_clicked(&self) {
        let dialog = ImportVaultDialog::new();

        dialog.connect_closure(
            "import",
            false,
            closure_local!(
                #[strong(rename_to = obj)]
                self,
                move |dialog: ImportVaultDialog| {
                    let vault = dialog.get_vault();
                    UserConfigManager::instance().add_vault(vault);
                    obj.refresh_model();
                    obj.set_view(View::Vaults);
                }
            ),
        );

        dialog.connect_closure(
            "close",
            false,
            closure_local!(move |dialog: ImportVaultDialog| {
                AdwDialogExt::close(&dialog);
            }),
        );

        let window = gio::Application::default()
            .unwrap()
            .downcast_ref::<VApplication>()
            .unwrap()
            .active_window()
            .unwrap()
            .clone();

        AdwDialogExt::present(&dialog, Some(&window));
    }

    fn present_post_creation_notice(&self, notice: Option<PostCreationNotice>) {
        let Some(notice) = notice else {
            return;
        };
        if !self.imp().settings.boolean("show-post-creation-notice") {
            return;
        }
        let dialog = PostCreationNoticeWindow::new(notice);
        self.imp()
            .post_creation_notice_dialog
            .replace(Some(dialog.clone()));
        AdwDialogExt::present(&dialog, Some(self));
    }

    pub fn refresh_clicked(&self) {
        self.refresh_model();
    }

    pub fn refresh_model(&self) {
        log::info!("refresh_model()");

        self.clear();

        UserConfigManager::instance().read_config();

        self.fill_list_store();

        self.imp().add_menu_button.set_sensitive(true);

        self.imp()
            .start_page_status_page
            .set_description(Some(&gettext("Add or import a Vault.")));

        if UserConfigManager::instance().get_map().is_empty() {
            self.set_view(View::Start);
        } else {
            self.set_view(View::Vaults);
        }
    }

    pub fn set_view(&self, view: View) {
        match view {
            View::Search => self.imp().window_stack.set_visible_child_name("search"),
            View::Start => {
                self.imp().window_stack.set_visible_child_name("start");
            }
            View::Vaults => {
                self.imp().window_stack.set_visible_child_name("vaults");
            }
        }
    }

    pub fn get_view(&self) -> Option<GString> {
        self.imp().window_stack.visible_child_name()
    }

    /// Returns the number of search results currently displayed.
    pub fn search_results_count(&self) -> u32 {
        *self.imp().search_results.borrow()
    }

    /// Returns whether the select mode is currently active.
    pub fn is_selected_mode(&self) -> bool {
        self.imp().select_toggle_button.is_active()
    }

    /// Returns whether the remove button is currently visible.
    pub fn remove_button_visible(&self) -> bool {
        self.imp().remove_button.is_visible()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::VApplication;
    use crate::test_utils;

    fn create_test_app() -> VApplication {
        VApplication::new()
    }

    fn create_test_window(app: &VApplication) -> ApplicationWindow {
        ApplicationWindow::new(app)
    }

    #[gtk::test]
    fn test_search_toggle_action() {
        test_utils::init_gtk();
        let app = create_test_app();
        let window = create_test_window(&app);

        // Search toggle should be insensitive initially (no vaults)
        assert!(
            !window.imp().search_toggle_button.is_sensitive(),
            "search toggle should be insensitive without vaults"
        );
    }

    #[gtk::test]
    fn test_select_mode_initially_off() {
        test_utils::init_gtk();
        let app = create_test_app();
        let window = create_test_window(&app);

        assert!(
            !window.is_selected_mode(),
            "select mode should be off initially"
        );
        assert!(
            !window.remove_button_visible(),
            "remove button should not be visible initially"
        );
    }

    #[gtk::test]
    fn test_view_switching() {
        test_utils::init_gtk();
        let app = create_test_app();
        let window = create_test_window(&app);

        // Initially shows start page (no vaults)
        let initial_view = window.get_view();
        assert_eq!(
            initial_view.as_deref(),
            Some("start"),
            "should show start page initially"
        );

        // Switch to vaults view
        window.set_view(View::Vaults);
        let vaults_view = window.get_view();
        assert_eq!(
            vaults_view.as_deref(),
            Some("vaults"),
            "should show vaults view"
        );

        // Switch to search view
        window.set_view(View::Search);
        let search_view = window.get_view();
        assert_eq!(
            search_view.as_deref(),
            Some("search"),
            "should show search view"
        );
    }

    #[gtk::test]
    fn test_search_results_count_initially_zero() {
        test_utils::init_gtk();
        let app = create_test_app();
        let window = create_test_window(&app);

        assert_eq!(
            window.search_results_count(),
            0,
            "search results should be 0 initially"
        );
    }

    #[gtk::test]
    fn test_post_creation_notice_is_presented_after_success() {
        test_utils::init_gtk();
        let settings = gio::Settings::new(APP_ID);
        let previous_value = settings.boolean("show-post-creation-notice");
        settings
            .set_boolean("show-post-creation-notice", true)
            .expect("setting should be writable");
        let app = create_test_app();
        app.register(None::<&gio::Cancellable>)
            .expect("application should register before presenting windows");
        let window = create_test_window(&app);
        window.present();
        let message = creation_message(Ok(()), &crate::backend::gocryptfs::Gocryptfs::default());

        let CreationMessage::Finished(Some(notice)) = message else {
            panic!("successful gocryptfs initialization should include a notice");
        };
        window.present_post_creation_notice(Some(notice));
        let retained_dialog = window.imp().post_creation_notice_dialog.borrow();
        assert!(
            retained_dialog
                .as_ref()
                .is_some_and(|dialog| dialog.is_visible())
        );
        settings
            .set_boolean("show-post-creation-notice", previous_value)
            .expect("setting should be restorable");
    }

    #[gtk::test]
    fn test_post_creation_notice_is_not_presented_when_backend_has_none() {
        test_utils::init_gtk();
        let app = create_test_app();
        let window = create_test_window(&app);
        let message = creation_message(Ok(()), &CryFs::default());

        let CreationMessage::Finished(notice) = message else {
            panic!("successful CryFS initialization should finish");
        };

        window.present_post_creation_notice(notice);
        assert!(window.imp().post_creation_notice_dialog.borrow().is_none());
    }

    #[gtk::test]
    fn test_failed_initialization_does_not_present_notice() {
        test_utils::init_gtk();
        let app = create_test_app();
        let window = create_test_window(&app);
        let message = creation_message(
            Err(BackendError::ToUser("initialization failed".to_string())),
            &crate::backend::gocryptfs::Gocryptfs::default(),
        );

        assert!(matches!(message, CreationMessage::Error(_)));
        window.present_post_creation_notice(None);
        assert!(window.imp().post_creation_notice_dialog.borrow().is_none());
    }

    #[gtk::test]
    fn test_post_creation_notice_is_suppressed_after_opt_out() {
        test_utils::init_gtk();
        let settings = gio::Settings::new(APP_ID);
        let previous_value = settings.boolean("show-post-creation-notice");
        settings
            .set_boolean("show-post-creation-notice", false)
            .expect("setting should be writable");
        let app = create_test_app();
        let window = create_test_window(&app);

        window.present_post_creation_notice(Some(PostCreationNotice {
            title: "Notice title".to_string(),
            body: "Notice body".to_string(),
        }));
        assert!(window.imp().post_creation_notice_dialog.borrow().is_none());

        settings
            .set_boolean("show-post-creation-notice", previous_value)
            .expect("setting should be restorable");
    }
}
