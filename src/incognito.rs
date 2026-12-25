//! Independent incognito windows (0.3.0).
//!
//! Each window owns its own ephemeral `WebContext`, `UserContentManager` and
//! session seed. Nothing is shared with the main window's storage, so cookies,
//! cache, localStorage and IndexedDB are isolated per incognito window and
//! vanish when it closes. Signal handlers hold only `Weak<Incognito>` so the
//! window is freed as soon as the user closes it.

use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, Entry, EventBox, Label, Orientation,
    Stack,
};
use rc_core::filter::{self, FilterList, SiteShield};
use rc_core::privacy::{antifp_js, SessionSeed};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use webkit2gtk::{
    CookieAcceptPolicy, CookieManagerExt, NavigationPolicyDecision, NavigationPolicyDecisionExt,
    PolicyDecisionExt, PolicyDecisionType, SettingsExt, URIRequestExt, UserContentInjectedFrames,
    UserContentManager, UserContentManagerExt, UserScriptInjectionTime, WebContext, WebContextExt,
    WebView, WebViewExt, WebsiteDataManagerExt,
};

const INCOG_NEW_TAB: &str = "about:rustchrome-incognito";

struct IncogTab {
    id: u64,
    view: WebView,
    tab_box: EventBox,
    title: Label,
    uri: RefCell<String>,
}

pub struct Incognito {
    me: RefCell<Weak<Incognito>>,
    window: ApplicationWindow,
    tabs: RefCell<Vec<Rc<IncogTab>>>,
    active: Cell<usize>,
    next_id: Cell<u64>,
    entry: Entry,
    stack: Stack,
    strip: GtkBox,
    ctx: WebContext,
    ucm: UserContentManager,
    filters: FilterList,
    shields: Vec<SiteShield>,
    _seed: SessionSeed,
}

fn add_script(ucm: &UserContentManager, code: String) {
    let script = webkit2gtk::UserScript::new(
        &code,
        UserContentInjectedFrames::AllFrames,
        UserScriptInjectionTime::Start,
        &[],
        &[],
    );
    ucm.add_script(&script);
}

fn incog_new_tab_html() -> String {
    r#"<!doctype html><html><head><meta charset="utf-8"><title>New incognito tab</title><style>
body{margin:0;height:100vh;display:flex;flex-direction:column;align-items:center;justify-content:center;
font-family:arial,sans-serif;background:#202124;color:#e8eaed}
.badge{padding:8px 16px;border-radius:999px;background:#3c4043;font-size:13px}
h1{font-weight:400;font-size:28px;margin:24px 0 8px}
p{color:#9aa0a6;max-width:460px;text-align:center;line-height:1.6;font-size:14px}
</style></head><body><div class="badge">Incognito</div>
<h1>Private window</h1><p>Cookies, cache and site data stay in memory and disappear
when this window closes. Sites will not see your other sessions.</p></body></html>"#
        .to_string()
}

impl Incognito {
    /// Open a new incognito window and keep it alive while it is open.
    pub fn open(
        app: &Application,
        hold: Rc<RefCell<Vec<Rc<Incognito>>>>,
        filters: &FilterList,
        shields: Vec<SiteShield>,
    ) {
        let window = ApplicationWindow::new(app);
        window.set_title("Incognito - RustChrome");
        window.set_default_size(1280, 800);
        window.set_icon_name(Some("web-browser"));

        let ctx = WebContext::new_ephemeral();
        ctx.set_preferred_languages(&["en-US", "en"]);
        if let Some(cm) = ctx.cookie_manager() {
            cm.set_accept_policy(CookieAcceptPolicy::NoThirdParty);
        }
        if let Some(dm) = ctx.website_data_manager() {
            dm.set_itp_enabled(true);
        }
        let ucm = UserContentManager::new();
        let seed = SessionSeed::new();
        let prefs = rc_core::store::Prefs::load();
        if prefs.antifp {
            add_script(&ucm, antifp_js(seed, prefs.strict));
        }
        let hosts = filter::guard_hosts(filters, prefs.block_ads, prefs.block_trackers);
        let default = prefs.block_ads || prefs.block_trackers;
        let cosmetics: &[filter::CosmeticRule] = if prefs.block_ads {
            &filters.cosmetics
        } else {
            &[]
        };
        add_script(&ucm, filter::guard_js(&hosts, &shields, default, cosmetics));

        let root = GtkBox::new(Orientation::Vertical, 0);
        let strip = GtkBox::new(Orientation::Horizontal, 0);
        strip.set_widget_name("tabstrip");
        let plus = Button::with_label("+");
        plus.set_relief(gtk::ReliefStyle::None);
        plus.set_tooltip_text(Some("New incognito tab (Ctrl+T)"));
        strip.pack_start(&plus, false, false, 0);
        let spacer = GtkBox::new(Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        strip.pack_end(&spacer, true, true, 0);

        let bar = GtkBox::new(Orientation::Horizontal, 4);
        bar.set_widget_name("toolbar");
        let badge = Label::new(Some("Incognito"));
        badge.set_tooltip_text(Some("Private window: nothing is written to disk"));
        bar.pack_start(&badge, false, false, 6);
        let back = Button::with_label("‹");
        let forward = Button::with_label("›");
        let reload = Button::with_label("↻");
        let entry = Entry::new();
        entry.set_hexpand(true);
        entry.set_placeholder_text(Some("Search or enter address"));
        bar.pack_start(&back, false, false, 0);
        bar.pack_start(&forward, false, false, 0);
        bar.pack_start(&reload, false, false, 0);
        bar.pack_start(&entry, true, true, 4);

        let stack = Stack::new();
        stack.set_hexpand(true);
        stack.set_vexpand(true);
        root.pack_start(&strip, false, false, 0);
        root.pack_start(&bar, false, false, 0);
        root.pack_start(&stack, true, true, 0);
        window.add(&root);

        let w = Rc::new(Incognito {
            me: RefCell::new(Weak::new()),
            window: window.clone(),
            tabs: RefCell::new(Vec::new()),
            active: Cell::new(0),
            next_id: Cell::new(1),
            entry,
            stack,
            strip,
            ctx,
            ucm,
            filters: filters.clone(),
            shields,
            _seed: seed,
        });
        *w.me.borrow_mut() = Rc::downgrade(&w);
        let w_weak = Rc::downgrade(&w);

        {
            let w = w_weak.clone();
            plus.connect_clicked(move |_| {
                if let Some(w) = w.upgrade() {
                    w.new_tab(INCOG_NEW_TAB);
                }
            });
        }
        {
            let w = w_weak.clone();
            let Some(incog) = w.upgrade() else { return };
            let ent = incog.entry.clone();
            ent.connect_activate(move |e| {
                let text = e.text().to_string();
                if let Some(w) = w.upgrade() {
                    if let Some(t) = w.current() {
                        w.navigate(&t, &text);
                    }
                }
            });
        }
        {
            let w = w_weak.clone();
            back.connect_clicked(move |_| {
                if let Some(w) = w.upgrade() {
                    if let Some(t) = w.current() {
                        t.view.go_back();
                    }
                }
            });
        }
        {
            let w = w_weak.clone();
            forward.connect_clicked(move |_| {
                if let Some(w) = w.upgrade() {
                    if let Some(t) = w.current() {
                        t.view.go_forward();
                    }
                }
            });
        }
        {
            let w = w_weak.clone();
            reload.connect_clicked(move |_| {
                if let Some(w) = w.upgrade() {
                    if let Some(t) = w.current() {
                        t.view.reload();
                    }
                }
            });
        }
        {
            let w = w_weak.clone();
            window.connect_key_press_event(move |_, ev| {
                use gtk::gdk::ModifierType;
                let ctrl = ev.state().contains(ModifierType::CONTROL_MASK);
                let key = ev.keyval().name().unwrap_or_default();
                match (ctrl, key.as_str()) {
                    (true, "t") | (true, "T") => {
                        if let Some(w) = w.upgrade() {
                            w.new_tab(INCOG_NEW_TAB);
                        }
                    }
                    (true, "w") | (true, "W") => {
                        if let Some(w) = w.upgrade() {
                            w.close_active();
                        }
                    }
                    (true, "l") | (true, "L") => {
                        if let Some(w) = w.upgrade() {
                            w.entry.grab_focus();
                            w.entry.select_region(0, -1);
                        }
                    }
                    (true, "q") | (true, "Q") => std::process::exit(0),
                    _ => return gtk::glib::Propagation::Proceed,
                }
                gtk::glib::Propagation::Stop
            });
        }
        {
            let hold = hold.clone();
            let win = window.clone();
            window.connect_delete_event(move |_, _| {
                hold.borrow_mut()
                    .retain(|x| x.window.as_ptr() != win.as_ptr());
                gtk::glib::Propagation::Proceed
            });
        }

        let url = std::env::var("RUSTCHROME_START_URL")
            .unwrap_or_else(|_| "https://www.google.com/".into());
        for u in url.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            w.new_tab(u);
        }
        window.show_all();
        hold.borrow_mut().push(w);
    }

    fn current(&self) -> Option<Rc<IncogTab>> {
        self.tabs.borrow().get(self.active.get()).cloned()
    }

    fn activate(&self, id: u64) {
        let tabs = self.tabs.borrow();
        if let Some(idx) = tabs.iter().position(|t| t.id == id) {
            self.active.set(idx);
            self.entry.set_text(&tabs[idx].uri.borrow());
            self.stack.set_visible_child_name(&format!("incog-{id}"));
            self.window.set_title(&format!(
                "{} - Incognito - RustChrome",
                tabs[idx].title.text()
            ));
        }
    }

    fn new_tab(&self, url: &str) -> Rc<IncogTab> {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        let label = Label::new(Some("New Tab"));
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_width_chars(12);
        let tab_btn = Button::new();
        tab_btn.set_relief(gtk::ReliefStyle::None);
        tab_btn.add(&label);
        let close = Button::with_label("×");
        close.set_relief(gtk::ReliefStyle::None);
        let inner = GtkBox::new(Orientation::Horizontal, 2);
        inner.pack_start(&tab_btn, true, true, 0);
        inner.pack_start(&close, false, false, 0);
        let tab_box = EventBox::new();
        tab_box.style_context().add_class("tab");
        tab_box.add(&inner);
        self.strip.pack_start(&tab_box, false, false, 0);
        tab_box.show_all();

        let view = WebView::builder()
            .web_context(&self.ctx)
            .user_content_manager(&self.ucm)
            .build();
        if let Some(s) = WebViewExt::settings(&view) {
            s.set_enable_developer_extras(false);
            s.set_javascript_can_open_windows_automatically(false);
            s.set_enable_dns_prefetching(false);
            s.set_enable_hyperlink_auditing(false);
            s.set_enable_media_stream(false);
        }
        let prefs = rc_core::store::Prefs::load();
        let filters = self.filters.clone();
        let shields = self.shields.clone();
        view.connect_decide_policy(move |v, decision, kind| {
            if kind != PolicyDecisionType::NavigationAction {
                return false;
            }
            let Some(nav) = decision.downcast_ref::<NavigationPolicyDecision>() else {
                return false;
            };
            let Some(target) = nav
                .navigation_action()
                .and_then(|a| a.request())
                .and_then(|r| r.uri())
                .map(|s| s.to_string())
            else {
                return false;
            };
            let site = v.uri().map(|s| s.to_string());
            let site_host = site.as_deref().and_then(rc_core::features::host_of);
            let third = rc_core::features::host_of(&target)
                .as_deref()
                .zip(site_host.as_deref())
                .map(|(a, b)| a != b);
            if !rc_core::is_allowed_navigation(&target)
                || filter::should_block(
                    &filters,
                    &shields,
                    &target,
                    site_host.as_deref(),
                    third,
                    prefs.block_ads,
                    prefs.block_trackers,
                )
            {
                decision.ignore();
                return true;
            }
            false
        });

        let page = format!("incog-{id}");
        self.stack.add_named(&view, &page);
        view.show();
        let tab = Rc::new(IncogTab {
            id,
            view: view.clone(),
            tab_box,
            title: label,
            uri: RefCell::new(String::new()),
        });
        self.tabs.borrow_mut().push(tab.clone());

        let w = self.me.borrow().clone();
        {
            let w = w.clone();
            let t = Rc::downgrade(&tab);
            view.connect_title_notify(move |v| {
                let (Some(w), Some(t)) = (w.upgrade(), t.upgrade()) else {
                    return;
                };
                let title = v.title().map(|s| s.to_string()).unwrap_or_default();
                t.title.set_text(&title);
                if w.active.get() == w.index_of(&t) {
                    w.window
                        .set_title(&format!("{title} - Incognito - RustChrome"));
                }
            });
        }
        {
            let w = w.clone();
            let t = Rc::downgrade(&tab);
            view.connect_uri_notify(move |v| {
                let (Some(w), Some(t)) = (w.upgrade(), t.upgrade()) else {
                    return;
                };
                let uri = v.uri().map(|s| s.to_string()).unwrap_or_default();
                *t.uri.borrow_mut() = uri.clone();
                if w.active.get() == w.index_of(&t) && !w.entry.has_focus() {
                    w.entry.set_text(&uri);
                }
            });
        }
        {
            let w = w.clone();
            let id = tab.id;
            tab_btn.connect_clicked(move |_| {
                if let Some(w) = w.upgrade() {
                    w.activate(id);
                }
            });
        }
        {
            let w = w.clone();
            let t = Rc::downgrade(&tab);
            close.connect_clicked(move |_| {
                if let (Some(w), Some(t)) = (w.upgrade(), t.upgrade()) {
                    w.close_tab(&t);
                }
            });
        }
        self.activate(id);
        self.navigate(&tab, url);
        tab
    }

    fn index_of(&self, tab: &IncogTab) -> usize {
        self.tabs
            .borrow()
            .iter()
            .position(|t| t.id == tab.id)
            .unwrap_or(usize::MAX)
    }

    fn close_tab(&self, tab: &IncogTab) {
        let idx = self.index_of(tab);
        if idx == usize::MAX {
            return;
        }
        let removed = self.tabs.borrow_mut().remove(idx);
        self.strip.remove(&removed.tab_box);
        self.stack.remove(&removed.view);
        let n = self.tabs.borrow().len();
        if n == 0 {
            self.window.close();
            return;
        }
        let next = self.tabs.borrow()[idx.min(n - 1)].id;
        self.activate(next);
    }

    fn close_active(&self) {
        if let Some(t) = self.current() {
            self.close_tab(&t);
        }
    }

    fn navigate(&self, tab: &IncogTab, input: &str) {
        let prefs = rc_core::store::Prefs::load();
        let url = rc_core::normalize(input, &prefs.engine);
        if input.trim().is_empty() || url == INCOG_NEW_TAB {
            tab.view.load_html(&incog_new_tab_html(), None);
            tab.uri.borrow_mut().clear();
            self.entry.set_text("");
        } else {
            self.entry.set_text(&url);
            tab.view.load_uri(&url);
        }
        tab.view.grab_focus();
    }
}
