use gtk::glib;
use gtk::prelude::*;
use std::path::Path;
use webkit2gtk::{DownloadExt, WebContext, WebContextExt};

pub fn connect(context: &WebContext, window: &gtk::ApplicationWindow) {
    let window = window.downgrade();
    context.connect_download_started(move |_, download| {
        let save_window = window.clone();
        download.connect_decide_destination(move |download, name| {
            let Some(window) = save_window.upgrade() else {
                download.cancel();
                return true;
            };

            let dialog = gtk::FileChooserNative::new(
                Some("Save attachment"),
                Some(&window),
                gtk::FileChooserAction::Save,
                Some("Save"),
                Some("Cancel"),
            );
            let safe_name = Path::new(name)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("attachment");
            dialog.set_current_name(safe_name);
            if let Some(folder) = glib::user_special_dir(glib::UserDirectory::Downloads) {
                dialog.set_current_folder(folder);
            }
            dialog.set_do_overwrite_confirmation(true);

            if dialog.run() == gtk::ResponseType::Accept
                && let Some(file) = dialog.file()
            {
                download.set_allow_overwrite(true);
                download.set_destination(&file.uri());
            } else {
                download.cancel();
            }
            true
        });

        let window = window.clone();
        download.connect_failed(move |_, error| {
            if error.matches(webkit2gtk::DownloadError::CancelledByUser) {
                return;
            }
            if let Some(window) = window.upgrade() {
                let dialog = gtk::MessageDialog::builder()
                    .transient_for(&window)
                    .modal(true)
                    .message_type(gtk::MessageType::Error)
                    .buttons(gtk::ButtonsType::Close)
                    .text("Couldn’t save the attachment")
                    .secondary_text(error.to_string())
                    .build();
                dialog.connect_response(|dialog, _| dialog.close());
                dialog.show();
            }
        });
    });
}
