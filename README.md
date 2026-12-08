# WhisperDesk

WhisperDesk is an unofficial Linux desktop app for WhatsApp Web. The Rust app uses Linux’s WebKitGTK engine and opens the real WhatsApp Web page. Link your account on the sign-in screen. WebKit stores the session and cache in a dedicated profile on this PC.

## Run the release binary

Download `whisperdesk` from [GitHub Releases](https://github.com/raghavdwd/whisperdesk/releases/latest). The binary was built on Omarchy for x86-64 Linux and needs GTK 3 and WebKitGTK 4.1. On Arch or Omarchy the package names are `gtk3` and `webkit2gtk-4.1`. If the binary is incompatible with your distribution, build from source below.

```sh
chmod +x whisperdesk
./whisperdesk
```

Press **Ctrl+R** or **F5** to reload, and **Ctrl+Q** or **Ctrl+W** to close. Web links open in your default browser. Attachment downloads prompt for a destination.

WhisperDesk configures WebKit to reclaim unused resources periodically while the window is open. WhatsApp Web handles loading and syncing your chats.

## Use less RAM

Close the app, then run `./whisperdesk --low-memory`. This mode uses a soft memory budget scoped to WhisperDesk. It needs a systemd user session with cgroup v2 and works best with compressed swap such as zram. A signed-in Omarchy test settled around 500 MiB, including the extra RAM used by compressed swap. Chat loading can take longer, and memory usage varies with the account and workload. Run `./whisperdesk` to switch back after closing the low-memory window.

## Build from source

Install Rust 1.88 or newer, a linker, `pkg-config`, and the development files for GTK 3 and WebKitGTK 4.1. The Arch packages above include those development files. On Debian or Ubuntu, the development packages are `libgtk-3-dev` and `libwebkit2gtk-4.1-dev`.

```sh
cargo build --release --locked
cargo test --release --locked
./target/release/whisperdesk
```

## Add to your app launcher

From the source directory after building, install the binary and desktop entry. Your session’s `PATH` needs to include `~/.local/bin`.

```sh
install -Dm755 target/release/whisperdesk ~/.local/bin/whisperdesk
install -Dm644 app.whisperdesk.WhisperDesk.desktop "${XDG_DATA_HOME:-$HOME/.local/share}/applications/app.whisperdesk.WhisperDesk.desktop"
```

WebKit keeps profile data under `${XDG_DATA_HOME:-$HOME/.local/share}/whisperdesk` and cache files under `${XDG_CACHE_HOME:-$HOME/.cache}/whisperdesk`. To disconnect your account, use WhatsApp’s **Linked devices** menu on your phone.
