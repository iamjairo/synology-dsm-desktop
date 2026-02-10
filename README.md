# Synology DSM Desktop

Desktop wrapper for Synology DSM that fixes keyboard shortcuts. Tired of Cmd+W closing your entire browser tab instead of just the DSM window? This fixes that.

<img src="screenshot.png" alt="Synology DSM Desktop" width="800" />

## What it does

- Wraps DSM in a native macOS app
- Cmd+W closes DSM windows (not the app)
- Remembers your NAS URL

## Install

Currently requires building from source with a rust toolchain and pnpm

```bash
pnpm tauri build
```

Post build you should be prompted to drag it to your Applications folder

## Usage

First launch asks for your NAS URL (e.g., `http://nas.local:5000`). After that it loads DSM automatically

Change NAS address: Menu → Synology DSM → Change NAS Address
