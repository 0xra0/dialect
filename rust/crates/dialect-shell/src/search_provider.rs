// Copyright 2020 gi-lom
// Copyright 2020 Nikita Kravets
// Copyright 2020 Rafael Mardojai CM
// Copyright 2021 Mufeed Ali
// Copyright 2023 Markus Göllnitz
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/search_provider/search_provider.in`.
//!
//! This is a separate `Gio.Application` service that exposes
//! `org.gnome.Shell.SearchProvider2`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gio::prelude::*;
use gio::subclass::prelude::*;

use dialect_providers::modules;
use dialect_providers::{AnyProvider, ProviderError, TranslationRequest};

use crate::defines::APP_ID;
use crate::models::gettext;
use crate::settings::Settings;

const CLIPBOARD_PREFIX: &str = "copy-to-clipboard";
const ERROR_PREFIX: &str = "translation-error";

const DBUS_INTERFACE: &str = r#"<!DOCTYPE node PUBLIC
'-//freedesktop//DTD D-BUS Object Introspection 1.0//EN'
'http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd'>
<node>
  <interface name="org.gnome.Shell.SearchProvider2">
    <method name="GetInitialResultSet">
      <arg type="as" name="terms" direction="in" />
      <arg type="as" name="results" direction="out" />
    </method>
    <method name="GetSubsearchResultSet">
      <arg type="as" name="previous_results" direction="in" />
      <arg type="as" name="terms" direction="in" />
      <arg type="as" name="results" direction="out" />
    </method>
    <method name="GetResultMetas">
      <arg type="as" name="identifiers" direction="in" />
      <arg type="aa{sv}" name="metas" direction="out" />
    </method>
    <method name="ActivateResult">
      <arg type="s" name="identifier" direction="in" />
      <arg type="as" name="terms" direction="in" />
      <arg type="u" name="timestamp" direction="in" />
    </method>
    <method name="LaunchSearch">
      <arg type="as" name="terms" direction="in" />
      <arg type="u" name="timestamp" direction="in" />
    </method>
  </interface>
</node>
"#;

fn make_provider() -> Option<AnyProvider> {
    let name = Settings::get().active_translator();
    modules::translators()
        .get(name.as_str())
        .copied()
        .map(|factory| factory())
}

fn provider_prettyname() -> String {
    let name = Settings::get().active_translator();
    modules::translators()
        .get(name.as_str())
        .copied()
        .map(|factory| factory().prettyname().to_string())
        .unwrap_or_default()
}

struct SearchState {
    loaded: bool,
    translations: HashMap<String, String>,
    src_language: Option<String>,
    dest_language: Option<String>,
    translator: Option<AnyProvider>,
}

impl SearchState {
    fn new() -> Self {
        let translator = make_provider();
        let src_language = translator.as_ref().and_then(|provider| {
            if provider.supports_detection() {
                Some("auto".to_string())
            } else {
                provider.recent_src_langs().first().cloned()
            }
        });
        Self {
            loaded: false,
            translations: HashMap::new(),
            src_language,
            dest_language: None,
            translator,
        }
    }
}

async fn load_translator(state: &Rc<RefCell<SearchState>>) -> Result<(), ProviderError> {
    if state.borrow().loaded {
        return Ok(());
    }

    let Some(mut provider) = make_provider() else {
        return Err(ProviderError::new("No translation provider is available"));
    };

    if let Err(err) = provider.init_trans().await {
        state.borrow_mut().translator = Some(provider);
        return Err(err);
    }

    let src_language = if provider.supports_detection() {
        Some("auto".to_string())
    } else {
        provider.recent_src_langs().first().cloned()
    };
    let dest_language = provider.recent_dest_langs().first().cloned();

    let weak_state = Rc::downgrade(state);
    provider.settings().gio().connect_changed(None, move |_settings, key| {
        let Some(state) = weak_state.upgrade() else { return };
        let mut state = state.borrow_mut();
        if key == "src-langs" || key == "dest-langs" {
            let updates = state.translator.as_ref().map(|provider| {
                let src = if provider.supports_detection() {
                    Some("auto".to_string())
                } else {
                    provider.recent_src_langs().first().cloned()
                };
                (src, provider.recent_dest_langs().first().cloned())
            });
            if let Some((src, dest)) = updates {
                state.src_language = src;
                state.dest_language = dest;
            }
        } else {
            state.loaded = false;
        }
    });

    let mut state = state.borrow_mut();
    state.translator = Some(provider);
    state.src_language = src_language;
    state.dest_language = dest_language;
    state.loaded = true;
    Ok(())
}

fn disabled_message(text: &str, provider_name: &str) -> String {
    gettext("Translate “{text}” with {provider_name}")
        .replace("{text}", text)
        .replace("{provider_name}", provider_name)
}

async fn get_initial_result_set(
    state: Rc<RefCell<SearchState>>,
    terms: Vec<String>,
) -> Vec<String> {
    let text = terms.join(" ");
    let settings = Settings::get();
    let live_enabled = settings.live_translation() && settings.sp_translation();

    if !live_enabled {
        return vec![disabled_message(&text, &provider_prettyname())];
    }

    let error_id = format!("{ERROR_PREFIX}{text}");
    if !state.borrow().loaded {
        if load_translator(&state).await.is_err() {
            state
                .borrow_mut()
                .translations
                .insert(error_id.clone(), gettext("Failed loading the translation service"));
            return vec![error_id];
        }
    }

    let (src_language, dest_language) = {
        let state = state.borrow();
        (state.src_language.clone(), state.dest_language.clone())
    };

    let (Some(src), Some(dest)) = (src_language, dest_language) else {
        return Vec::new();
    };
    if src == dest || text.is_empty() {
        return Vec::new();
    }

    let denormalized = {
        let state = state.borrow();
        state
            .translator
            .as_ref()
            .map(|provider| provider.langs().denormalize(&[src.as_str(), dest.as_str()]))
            .unwrap_or_default()
    };
    let (src_lang, dest_lang) = match denormalized.as_slice() {
        [src_lang, dest_lang, ..] => (src_lang.clone(), dest_lang.clone()),
        _ => return Vec::new(),
    };

    let provider = state.borrow_mut().translator.take();
    let Some(mut provider) = provider else {
        return Vec::new();
    };
    let result = provider
        .translate(TranslationRequest::new(text.clone(), src_lang, dest_lang))
        .await;
    state.borrow_mut().translator = Some(provider);

    match result {
        Ok(translation) => {
            state
                .borrow_mut()
                .translations
                .insert(text.clone(), translation.text);
            vec![text.clone(), format!("{CLIPBOARD_PREFIX}{text}")]
        }
        Err(err) => {
            log::error!("{err}");
            let message = match err {
                ProviderError::Request(_) => {
                    gettext("Translation failed, check for network issues")
                }
                ProviderError::ApiKeyInvalid(_) => gettext("The provided API key is invalid"),
                ProviderError::ApiKeyRequired(_) => {
                    gettext("API key is required to use the service")
                }
                _ => gettext("Translation failed"),
            };
            state.borrow_mut().translations.insert(error_id.clone(), message);
            vec![error_id]
        }
    }
}

fn meta(entries: Vec<(&str, glib::Variant)>) -> HashMap<String, glib::Variant> {
    entries
        .into_iter()
        // The a{sv} dictionary builder needs each value wrapped as a variant;
        // `Variant` -> `Variant` conversion is otherwise the identity.
        .map(|(key, value)| (key.to_string(), glib::Variant::from_variant(&value)))
        .collect()
}

fn get_result_metas(
    state: &Rc<RefCell<SearchState>>,
    ids: &[String],
) -> Vec<HashMap<String, glib::Variant>> {
    let Some(translate_id) = ids.first().cloned() else {
        return Vec::new();
    };

    if ids.len() == 1 {
        let text = state
            .borrow()
            .translations
            .get(&translate_id)
            .cloned()
            .unwrap_or_else(|| translate_id.clone());
        vec![meta(vec![
            ("id", translate_id.into()),
            ("name", text.into()),
        ])]
    } else if ids.len() == 2
        && state.borrow().translations.contains_key(&translate_id)
        && ids[1] == format!("{CLIPBOARD_PREFIX}{translate_id}")
    {
        let (text, description) = {
            let mut state = state.borrow_mut();
            let text = state.translations.remove(&translate_id).unwrap_or_default();
            let description = if let Some(dest) = state.dest_language.clone() {
                let lang = state
                    .translator
                    .as_ref()
                    .map(|provider| provider.get_lang_name(&dest))
                    .unwrap_or_default();
                let language = if lang.is_empty() { dest } else { lang };
                format!("{language} — {}", provider_prettyname())
            } else {
                String::new()
            };
            state.translations.clear();
            (text, description)
        };
        vec![
            meta(vec![
                ("id", translate_id.clone().into()),
                ("name", text.clone().into()),
                ("description", description.into()),
            ]),
            meta(vec![
                ("id", ids[1].clone().into()),
                ("name", gettext("Copy").into()),
                ("description", gettext("Copy translation to clipboard").into()),
                ("clipboardText", text.into()),
            ]),
        ]
    } else {
        ids.iter()
            .map(|id| {
                meta(vec![
                    ("id", id.clone().into()),
                    ("name", id.clone().into()),
                ])
            })
            .collect()
    }
}

fn launch_search(terms: &[String]) {
    let text = terms.join(" ");
    let binary = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|dir| dir.join("dialect")))
        .filter(|path| path.exists())
        .map(|path| path.into_os_string())
        .unwrap_or_else(|| "dialect".into());
    if let Err(err) = std::process::Command::new(binary)
        .arg("--text")
        .arg(text)
        .spawn()
    {
        log::error!("Could not launch Dialect from search provider: {err}");
    }
}

fn activate_result(result_id: &str, terms: &[String]) {
    if !result_id.starts_with(CLIPBOARD_PREFIX) {
        launch_search(terms);
    }
}

fn dispatch(
    app: &SearchProviderApplication,
    state: &Rc<RefCell<SearchState>>,
    method: &str,
    parameters: &glib::Variant,
    invocation: gio::DBusMethodInvocation,
) {
    match method {
        "GetInitialResultSet" => {
            let terms = parameters
                .get::<(Vec<String>,)>()
                .map(|(terms,)| terms)
                .unwrap_or_default();
            let state = state.clone();
            let hold = app.hold();
            glib::spawn_future_local(async move {
                let results = get_initial_result_set(state, terms).await;
                let value = glib::Variant::from((results,));
                invocation.return_value(Some(&value));
                drop(hold);
            });
        }
        "GetSubsearchResultSet" => {
            let (_previous, terms) = parameters
                .get::<(Vec<String>, Vec<String>)>()
                .unwrap_or_default();
            let state = state.clone();
            let hold = app.hold();
            glib::spawn_future_local(async move {
                let results = get_initial_result_set(state, terms).await;
                let value = glib::Variant::from((results,));
                invocation.return_value(Some(&value));
                drop(hold);
            });
        }
        "GetResultMetas" => {
            let ids = parameters
                .get::<(Vec<String>,)>()
                .map(|(ids,)| ids)
                .unwrap_or_default();
            let metas = get_result_metas(state, &ids);
            let value = glib::Variant::from((metas,));
            invocation.return_value(Some(&value));
        }
        "ActivateResult" => {
            let (result_id, terms, _timestamp) = parameters
                .get::<(String, Vec<String>, u32)>()
                .unwrap_or_default();
            activate_result(&result_id, &terms);
            invocation.return_value(None);
        }
        "LaunchSearch" => {
            let (terms, _timestamp) = parameters
                .get::<(Vec<String>, u32)>()
                .unwrap_or_default();
            launch_search(&terms);
            invocation.return_value(None);
        }
        _ => invocation.return_value(None),
    }
}

mod imp {
    use super::*;

    pub struct SearchProviderApplication {
        pub state: Rc<RefCell<SearchState>>,
        pub registration: RefCell<Option<gio::RegistrationId>>,
    }

    impl Default for SearchProviderApplication {
        fn default() -> Self {
            Self {
                state: Rc::new(RefCell::new(SearchState::new())),
                registration: RefCell::new(None),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for SearchProviderApplication {
        const NAME: &'static str = "DialectSearchProvider";
        type Type = super::SearchProviderApplication;
        type ParentType = gio::Application;
    }

    impl ObjectImpl for SearchProviderApplication {
        fn constructed(&self) {
            self.parent_constructed();
            let app = self.obj();
            app.set_application_id(Some(&format!("{APP_ID}.SearchProvider")));
            app.set_flags(gio::ApplicationFlags::IS_SERVICE);
            app.set_inactivity_timeout(10_000);

            let weak_state = Rc::downgrade(&self.state);
            Settings::get().connect_provider_changed(move |kind, _name| {
                if kind == "translator" {
                    if let Some(state) = weak_state.upgrade() {
                        state.borrow_mut().loaded = false;
                    }
                }
            });
        }
    }

    impl ApplicationImpl for SearchProviderApplication {
        fn dbus_register(
            &self,
            connection: &gio::DBusConnection,
            object_path: &str,
        ) -> Result<(), glib::Error> {
            let node = gio::DBusNodeInfo::for_xml(DBUS_INTERFACE)?;
            let interface = node
                .lookup_interface("org.gnome.Shell.SearchProvider2")
                .expect("valid search provider introspection XML");
            let app = self.obj().clone();
            let state = self.state.clone();
            let registration = connection
                .register_object(object_path, &interface)
                .method_call(move |_conn, _sender, _obj, _iface, method, params, invocation| {
                    dispatch(&app, &state, method, &params, invocation);
                })
                .build()?;
            *self.registration.borrow_mut() = Some(registration);
            Ok(())
        }
    }
}

glib::wrapper! {
    pub struct SearchProviderApplication(ObjectSubclass<imp::SearchProviderApplication>)
        @extends gio::Application,
        @implements gio::ActionGroup, gio::ActionMap;
}

impl SearchProviderApplication {
    pub fn new() -> Self {
        glib::Object::builder().build()
    }
}

impl Default for SearchProviderApplication {
    fn default() -> Self {
        Self::new()
    }
}

/// Entry point for the `dialect-search-provider` binary.
pub fn run() -> glib::ExitCode {
    crate::locale::init();
    let app = SearchProviderApplication::new();
    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_state() -> Rc<RefCell<SearchState>> {
        Rc::new(RefCell::new(SearchState {
            loaded: false,
            translations: HashMap::new(),
            src_language: None,
            dest_language: None,
            translator: None,
        }))
    }

    #[test]
    fn result_metas_match_search_provider_signature() {
        let state = empty_state();
        state
            .borrow_mut()
            .translations
            .insert("Привіт".to_string(), "Hello".to_string());

        let metas = get_result_metas(&state, &["Привіт".to_string()]);
        let value = glib::Variant::from((metas,));
        assert_eq!(value.type_().as_str(), "(aa{sv})");

        let metas = get_result_metas(
            &state,
            &["Привіт".to_string(), format!("{CLIPBOARD_PREFIX}Привіт")],
        );
        let value = glib::Variant::from((metas,));
        assert_eq!(value.type_().as_str(), "(aa{sv})");
    }

    #[test]
    fn disabled_message_matches_python_template() {
        assert_eq!(
            disabled_message("hello", "Strata (Local AI)"),
            "Translate “hello” with Strata (Local AI)"
        );
    }

    #[test]
    fn result_id_only_opens_app_when_not_clipboard() {
        // Pure prefix check mirrors `ActivateResult`.
        assert!("copy-to-clipboardHi".starts_with(CLIPBOARD_PREFIX));
        assert!(!"translation-errorHi".starts_with(CLIPBOARD_PREFIX));
    }
}
