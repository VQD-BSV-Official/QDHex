<h1 align="center">QDHex</h1>

<p align="center">A hex editor written in Rust with egui.</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-1.100-orange?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 1.100"></a>
  <a href="https://github.com/emilk/egui"><img src="https://img.shields.io/badge/egui-GUI-blue?style=for-the-badge&logo=egui&logoColor=white" alt="egui"></a>
  <a href="#license"><img src="https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-green?style=for-the-badge" alt="License: MIT OR Apache-2.0"></a>
</p>

<p align="center">
  <img src="./docs/images/mockup.png" alt="mockup">
</p>

## Features

- Multiple tabs, with Save As and Save All
- Editing with undo/redo, delete, copy and paste (insert or overwrite)
- Find next, find previous and find all
- Select Block and jump-to-position
- Data inspection, number parsing and text encoding
- Disk and sector dialogs with MBR/GPT partition names

## Getting Started

With a recent [Rust toolchain](https://rustup.rs/) installed, run this in the project folder:

```bash
cargo run --release
```

## Project Structure
<details>
<summary>Show structure</summary>

```text
QDHex/
├── build.rs                  # Build script
├── Cargo.toml, Cargo.lock    # Dependencies and configuration
├── assets/
│   ├── icons/                # UI icons
│   └── logo/                 # Project logos
└── src/
    ├── main.rs               # Entry point, window setup, load_icon
    ├── app.rs                # App struct and tab management
    ├── util.rs               # Read/write, number parsing, encoding, inspect
    ├── model/
    │   ├── mod.rs            # Re-exports Tab, Op, Pat, etc.
    │   ├── tab.rs            # Open/save, read, jump, copy/paste
    │   ├── edit.rs           # Edit operations, undo/redo
    │   ├── find.rs           # Search logic and Find dialog state
    │   └── disk.rs           # Drives, partitions, MBR/GPT names
    └── ui/
        ├── mod.rs            # eframe::App::update
        ├── widgets.rs        # Shared widgets and themes
        ├── grid.rs           # Hex grid view
        ├── disk.rs           # Disk dialogs (DiskDlg, SecDlg)
        └── dialogs/
            └── select_block.rs   # Select Block dialog
```
</details>

## Contributing & Support

Contributions are welcome!

- Open an **Issue** to report bugs, suggest features or share feedback. Include steps to reproduce, expected behavior and error messages.
- Submit a **Pull Request** with fixes, improvements or new features.

If QDHex helps you, consider donating:

<a href="https://www.paypal.com/paypalme/QDaiDev08">
  <img src="https://img.shields.io/badge/Donate-PayPal-00457C?style=for-the-badge&logo=paypal&logoColor=white" alt="Donate with PayPal">
</a>
