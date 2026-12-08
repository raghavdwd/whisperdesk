use gtk::prelude::*;
use gtk::{gio, glib};
use std::fs::DirBuilder;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::ExitCode;
use url::Url;
use webkit2gtk::{
    CacheModel, CookieManagerExt, CookiePersistentStorage, LoadEvent, NavigationPolicyDecision,
    NavigationPolicyDecisionExt, NetworkError, PolicyDecisionExt, PolicyDecisionType, PolicyError,
    ResponsePolicyDecision, ResponsePolicyDecisionExt, URIRequestExt, WebContext, WebContextExt,
    WebView, WebViewExt, WebsiteDataManager,
};

const APP_ID: &str = "app.whisperdesk.WhisperDesk";
const APP_NAME: &str = "WhisperDesk";
const WHATSAPP: &str = "https://web.whatsapp.com/";

fn main() -> ExitCode {
    glib::set_prgname(Some(APP_ID));
    let app = gtk::Application::builder().application_id(APP_ID).build();
    memory::register_option(&app);
    app.connect_activate(|app| {
        if let Some(window) = app.active_window() {
            window.present();
        } else if let Err(error) = open_window(app) {
            eprintln!("{APP_NAME}: {error}");
            let dialog = gtk::MessageDialog::builder()
                .message_type(gtk::MessageType::Error)
                .buttons(gtk::ButtonsType::Close)
                .text("Couldn’t open the WhatsApp profile")
                .secondary_text(error.to_string())
                .build();
            dialog.set_application(Some(app));
            dialog.connect_response(|dialog, _| dialog.close());
            dialog.show();
        }
    });
    u8::try_from(app.run().value()).map_or(ExitCode::FAILURE, ExitCode::from)
}

fn web_context() -> io::Result<WebContext> {
    let data = glib::user_data_dir().join("whisperdesk");
    let cache = glib::user_cache_dir().join("whisperdesk");
    for path in [&data, &cache] {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)
            .map_err(|error| {
                io::Error::new(error.kind(), format!("{}: {error}", path.display()))
            })?;
    }

    let memory = memory::configure_webkit();
    let manager = WebsiteDataManager::builder()
        .base_data_directory(profile_path(&data)?)
        .base_cache_directory(profile_path(&cache)?)
        .build();
    let context = WebContext::builder()
        .website_data_manager(&manager)
        .memory_pressure_settings(&memory)
        .build();
    context.set_cache_model(CacheModel::DocumentBrowser);
    let cookies = context
        .cookie_manager()
        .ok_or_else(|| io::Error::other("WebKit could not start its cookie store"))?;
    cookies.set_persistent_storage(
        profile_path(&data.join("cookies.sqlite"))?,
        CookiePersistentStorage::Sqlite,
    );
    Ok(context)
}

fn profile_path(path: &Path) -> io::Result<&str> {
    path.to_str()
        .ok_or_else(|| io::Error::other(format!("Unsupported profile path: {}", path.display())))
}

fn open_window(app: &gtk::Application) -> io::Result<()> {
    let context = web_context()?;
    let view = WebView::with_context(&context);
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title(APP_NAME)
        .icon_name("internet-chat")
        .default_width(1100)
        .default_height(780)
        .build();

    let header = gtk::HeaderBar::builder()
        .title(APP_NAME)
        .show_close_button(true)
        .build();
    let reload_button =
        gtk::Button::from_icon_name(Some("view-refresh-symbolic"), gtk::IconSize::Button);
    reload_button.set_tooltip_text(Some("Reload WhatsApp (Ctrl+R)"));
    reload_button.set_action_name(Some("win.reload"));
    header.pack_start(&reload_button);
    window.set_titlebar(Some(&header));

    let reload = gio::SimpleAction::new("reload", None);
    let reload_view = view.clone();
    reload.connect_activate(move |_, _| reload_view.load_uri(WHATSAPP));
    window.add_action(&reload);
    app.set_accels_for_action("win.reload", &["<Primary>r", "F5"]);

    let quit = gio::SimpleAction::new("close", None);
    let weak_window = window.downgrade();
    quit.connect_activate(move |_, _| {
        if let Some(window) = weak_window.upgrade() {
            window.close();
        }
    });
    window.add_action(&quit);
    app.set_accels_for_action("win.close", &["<Primary>q", "<Primary>w"]);

    let message = gtk::Label::builder().wrap(true).xalign(0.0).build();
    let info = gtk::InfoBar::builder()
        .message_type(gtk::MessageType::Error)
        .revealed(false)
        .build();
    info.content_area().add(&message);
    info.add_button("Retry", gtk::ResponseType::Apply);
    let retry = reload.downgrade();
    info.connect_response(move |_, _| {
        if let Some(retry) = retry.upgrade() {
            retry.activate(None);
        }
    });

    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.pack_start(&info, false, false, 0);
    body.pack_start(&view, true, true, 0);
    window.add(&body);

    let load_info = info.clone();
    view.connect_load_changed(move |_, event| {
        if event == LoadEvent::Started {
            load_info.set_revealed(false);
        }
    });
    let error_info = info.clone();
    let error_message = message.clone();
    view.connect_load_failed(move |_, _, _, error| {
        if !error.matches(NetworkError::Cancelled)
            && !error.matches(PolicyError::FrameLoadInterruptedByPolicyChange)
        {
            error_message.set_text(&format!("Couldn’t load WhatsApp Web. {error}"));
            error_info.set_revealed(true);
        }
        true
    });
    view.connect_web_process_terminated(move |_, _| {
        message.set_text("WhatsApp Web stopped unexpectedly. Reload to reconnect.");
        info.set_revealed(true);
    });

    connect_navigation(&view);
    downloads::connect(&context, &window);
    window.show_all();
    view.load_uri(WHATSAPP);
    Ok(())
}

fn connect_navigation(view: &WebView) {
    view.connect_decide_policy(|_, decision, kind| {
        if kind == PolicyDecisionType::Response {
            let Some(response) = decision.downcast_ref::<ResponsePolicyDecision>() else {
                return false;
            };
            if response.is_main_frame_main_resource()
                && let Some(uri) = response.request().and_then(|request| request.uri())
                && !is_whatsapp(&uri)
            {
                decision.ignore();
                return true;
            }
            return false;
        }

        let Some(action) = decision
            .downcast_ref::<NavigationPolicyDecision>()
            .and_then(|navigation| navigation.navigation_action())
        else {
            return false;
        };
        let Some(uri) = action.request().and_then(|request| request.uri()) else {
            return false;
        };
        if kind == PolicyDecisionType::NewWindowAction
            || (action.is_user_gesture() && !is_whatsapp(&uri))
        {
            decision.ignore();
            if action.is_user_gesture()
                && let Ok(url) = Url::parse(&uri)
                && matches!(url.scheme(), "http" | "https" | "mailto")
            {
                gio::AppInfo::launch_default_for_uri_async(
                    url.as_str(),
                    None::<&gio::AppLaunchContext>,
                    None::<&gio::Cancellable>,
                    |result| {
                        if let Err(error) = result {
                            eprintln!("{APP_NAME}: Couldn’t open link: {error}");
                        }
                    },
                );
            }
            return true;
        }
        false
    });
}

fn is_whatsapp(uri: &str) -> bool {
    Url::parse(uri).is_ok_and(|url| {
        if url.scheme() == "blob" {
            return url.origin().ascii_serialization() == "https://web.whatsapp.com";
        }
        url.scheme() == "https"
            && url.host_str() == Some("web.whatsapp.com")
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

mod downloads;
mod memory;

#[cfg(test)]
mod tests {
    use super::is_whatsapp;

    #[test]
    fn recognizes_only_the_whatsapp_web_origin() {
        assert!(is_whatsapp("https://web.whatsapp.com/"));
        assert!(is_whatsapp("https://WEB.WHATSAPP.COM:443/send"));
        assert!(is_whatsapp("blob:https://web.whatsapp.com/attachment"));
        for outside in [
            "http://web.whatsapp.com/",
            "https://web.whatsapp.com.evil.test/",
            "https://web.whatsapp.com@evil.test/",
            "https://evil.test@web.whatsapp.com/",
            "https://web.whatsapp.com:444/",
            "blob:https://evil.test/attachment",
            "file:///tmp/download",
        ] {
            assert!(!is_whatsapp(outside), "{outside}");
        }
    }
}
