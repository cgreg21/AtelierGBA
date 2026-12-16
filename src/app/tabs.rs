use super::*;

impl Studio {
    /// Retient la scène ou le script de l’onglet affiché.
    pub(crate) fn sync_screen(&self) {
        let name = self
            .tabs
            .current_page()
            .and_then(|i| self.tabs.nth_page(Some(i)))
            .map(|p| p.widget_name().to_string())
            .unwrap_or_default();
        let (scene, script) = {
            let data = self.data.borrow();
            (data["scene"][&name].is_object(), data["script"][&name].is_string())
        };
        if scene {
            self.viewed.borrow_mut().0 = name.clone();
        }
        if script {
            self.viewed.borrow_mut().1 = name;
        }
    }
    /// Arrête le jeu dans mGBA intégré.
    pub(crate) fn halt(&self) {
        self.playing.set(false);
        if let Some(m) = self.emu.borrow_mut().as_mut() {
            m.stop()
        }
        self.pause.set_icon_name("media-playback-start-symbolic");
        self.screen.queue_draw();
        self.status.set_text("mGBA arrêté");
    }
    pub(crate) fn open(self: &Rc<Self>, k: &'static str, name: &str) {
        plugins::emit("opened", serde_json::json!({ "kind": k, "name": name }));
        self.show_panel(dock::EDIT);
        for i in 0..self.tabs.n_pages() {
            if self.tabs.nth_page(Some(i)).unwrap().widget_name() == name {
                self.tabs.set_current_page(Some(i));
                return;
            }
        }
        let page = if k == "scene" {
            world::page(self, name)
        } else if k == "script" {
            editor::script(self, name)
        } else if k == "musique" && module::is_song(&self.data.borrow()["musique"][name]) {
            tracker_ui::page(self, name)
        } else {
            let container = col(0);
            let page = editor::grid(self, k, name);
            let scroll = gtk::ScrolledWindow::builder()
                .child(&page)
                .vexpand(true)
                .hexpand(true)
                .build();
            container.append(&scroll);
            container
        };
        page.set_widget_name(name);
        page.add_css_class("editor");
        let tab = row(6);
        tab.append(&file_label(k, name));
        let close = icon("window-close-symbolic", "Fermer l’onglet");
        close.add_css_class("tab-close");
        let tabs = self.tabs.clone();
        let weak = page.downgrade();
        close.connect_clicked(move |_| {
            if let Some(page) = weak.upgrade() {
                if let Some(i) = tabs.page_num(&page) {
                    tabs.remove_page(Some(i))
                }
            }
        });
        tab.append(&close);
        let i = self.tabs.append_page(&page, Some(&tab));
        self.tabs.set_tab_reorderable(&page, true);
        self.tabs.set_current_page(Some(i));
    }
}
