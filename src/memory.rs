use gtk::prelude::*;
use gtk::{gio, glib};
use std::io;
use std::os::unix::process::CommandExt;
use std::process::Command;
use webkit2gtk::{MemoryPressureSettings, WebsiteDataManager};

const LOW_MEMORY_FLAG: &str = "--low-memory";
const LOW_MEMORY_ENV: &str = "WHISPERDESK_LOW_MEMORY";

pub fn register_option(app: &gtk::Application) {
    app.add_main_option(
        "low-memory",
        0u8.into(),
        glib::OptionFlags::NONE,
        glib::OptionArg::None,
        "Use less RAM with an app-specific systemd soft limit",
        None,
    );
    app.connect_handle_local_options(|_, options| {
        if !options.contains("low-memory") {
            return -1;
        }
        match launch_low_memory() {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("{}: {error}", super::APP_NAME);
                1
            }
        }
    });
}

pub fn configure_webkit() -> MemoryPressureSettings {
    if std::env::var_os(LOW_MEMORY_ENV).as_deref() == Some("1".as_ref()) {
        WebsiteDataManager::set_memory_pressure_settings(&mut pressure_settings(128, 8.0));
        pressure_settings(256, 8.0)
    } else {
        pressure_settings(1024, 15.0)
    }
}

fn pressure_settings(budget_mib: u32, interval_seconds: f64) -> MemoryPressureSettings {
    let mut memory = MemoryPressureSettings::new();
    memory.set_memory_limit(budget_mib);
    memory.set_poll_interval(interval_seconds);
    memory.set_kill_threshold(0.0);
    memory
}

fn launch_low_memory() -> io::Result<()> {
    let bus = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>)
        .map_err(io::Error::other)?;
    let running = bus
        .call_sync(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "NameHasOwner",
            Some(&(super::APP_ID,).to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            2000,
            None::<&gio::Cancellable>,
        )
        .map_err(io::Error::other)?;
    if running.get::<(bool,)>() == Some((true,)) {
        return Err(io::Error::other(
            "Close WhisperDesk before switching memory modes.",
        ));
    }

    let error = Command::new("systemd-run")
        .args([
            "--user",
            "--scope",
            "--quiet",
            "--collect",
            "--property=MemoryHigh=280M",
            "--",
        ])
        .arg(std::env::current_exe()?)
        .args(
            std::env::args_os()
                .skip(1)
                .filter(|arg| arg != LOW_MEMORY_FLAG),
        )
        .env(LOW_MEMORY_ENV, "1")
        .env("JSC_forceMiniVMMode", "true")
        .env("JSC_smallHeapGrowthFactor", "1.25")
        .env("JSC_mediumHeapGrowthFactor", "1.25")
        .exec();
    Err(io::Error::new(
        error.kind(),
        format!("Couldn’t start the low-memory scope. {error}"),
    ))
}
