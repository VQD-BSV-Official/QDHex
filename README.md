<p align="center">
  <img src="./assets/source/qdhex-mark.png" width="79">
</p>
<h1 align="center">QDHex - Hex Editor</h1>
<p align="center">
  <em>A hex editor for files and disks</em>
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-1.100-orange?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 1.100"></a>
  <a href="https://github.com/emilk/egui"><img src="https://img.shields.io/badge/egui-GUI-blue?style=for-the-badge&logo=egui&logoColor=white" alt="egui"></a>
  <a href="#license"><img src="https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-green?style=for-the-badge" alt="License: MIT OR Apache-2.0"></a>
</p>

<p align="center">
  <img src="./docs/images/mockup.png" alt="mockup">
</p>

## 🚀 Build
With a recent [Rust toolchain](https://rustup.rs/) installed, run this in the project folder:

```bash
cargo run --release
```

---
## Project Structure
Click a section to expand it.

<details>
<summary>📁 File tree</summary>

```text
QDHex/
├── build.rs                  # Windows icon and file info
├── Cargo.toml, Cargo.lock    # Dependencies and configuration
├── assets/
│   ├── icons/                # UI icons
│   └── logo/                 # Project logos
├── docs/
│   └── images/               # README screenshots
└── src/
    ├── main.rs               # Entry point, window setup, saved settings
    ├── app.rs                # App state, tabs, save and find commands
    ├── util.rs               # Read/write, number parsing, encodings, inspector
    ├── model/                # Data and logic, no drawing
    │   ├── mod.rs            # Module exports
    │   ├── tab.rs            # Open/save, read, jump, copy/cut
    │   ├── edit.rs           # Paste, insert, delete, undo/redo
    │   ├── find.rs           # Search logic and Find dialog state
    │   ├── compare.rs        # File comparison
    │   ├── mark.rs           # Bookmarks
    │   ├── recent.rs         # Recent files
    │   ├── job.rs            # Save / Save As / Export with progress
    │   └── disk.rs           # Drives, partitions, MBR/GPT names
    └── ui/
        ├── mod.rs            # Menus, toolbar, panels, main loop
        ├── widgets.rs        # Shared widgets and themes
        ├── grid.rs           # Hex grid view and keyboard input
        ├── compare.rs        # Compare view
        ├── disk.rs           # Disk and sector size dialogs
        ├── entropy.rs        # Entropy bar and regions
        ├── recent.rs         # Recent list and start screen
        └── dialogs/
            ├── mod.rs            # Module exports
            ├── export.rs         # Export dialog and progress bar
            └── select_block.rs   # Select Block dialog
```

</details>

<details>
<summary>🗂️ Files and tabs</summary>

- Create a new file (`Ctrl+N`) or open several files at once (`Ctrl+O`). You can also drop files onto the window or pass them on the command line.
- Each file has its own tab. Switch with `Ctrl+Tab` / `Ctrl+Shift+Tab` and close with `Ctrl+W`.
- The Recent list keeps the last 5 files plus any you pin, and returns to your last cursor position.
- Files that can't be opened for writing are marked **Read only**.
- QDHex asks before closing a tab or exiting with unsaved changes.

**Source:** `src/app.rs`, `src/model/tab.rs`, `src/model/recent.rs`, `src/ui/recent.rs`

</details>

<details>
<summary>✏️ Editing</summary>

- Type over bytes in the Hex column or characters in the Text column.
- **Paste** (`Ctrl+V`) inserts bytes, or replaces the selection.
- **Paste Write** (`Ctrl+B`) overwrites from the cursor and appends anything past the end.
- Delete bytes with `Del` / `Backspace`, or cut them with `Ctrl+X` (up to 1 MiB).
- Copy as hex or text with `Ctrl+C` (first 1 MiB), or copy the offset with `Ctrl+Shift+C`.
- Undo with `Ctrl+Z`, redo with `Ctrl+Y` or `Ctrl+Shift+Z`.
- Changed and inserted bytes are highlighted.

**Source:** `src/model/edit.rs`, `src/model/tab.rs`, `src/ui/grid.rs`

</details>

<details>
<summary>💾 Saving</summary>

- **Save** (`Ctrl+S`) and **Save As** (`Ctrl+Shift+S`).
- Overwrite-only changes to an existing file are written in place, **without a backup**.
- If bytes were inserted or deleted, the file is rewritten and the original is kept as `.bak`.
- Long writes show progress and can be cancelled with `Esc`.

**Source:** `src/app.rs`, `src/model/tab.rs`, `src/model/job.rs`

</details>

<details>
<summary>🔍 Search and navigation</summary>

- **Find** (`Ctrl+F`) hex patterns with `??` wildcards, or text with optional case matching and UTF-16 LE.
- **Find next / previous** with `F3` / `Shift+F3`.
- **Find All** lists up to 200,000 matches with surrounding bytes, and keeps up to 8 result tabs.
- **Go to** (`Ctrl+G`) accepts absolute offsets, `0x…`, `0o…`, `+N` and `-N`.
- **Select block** (`Ctrl+E`) by start, end or length.
- **Bookmarks**: toggle with `Ctrl+D`, jump with `F2` / `Shift+F2`.
- Inserting or deleting bytes clears search results and bookmarks.

**Source:** `src/model/find.rs`, `src/model/mark.rs`, `src/ui/mod.rs`, `src/ui/dialogs/select_block.rs`

</details>

<details>
<summary>⚖️ Compare files</summary>

- Compare two open files with `Ctrl+K`, side by side.
- Detect inserted, deleted and replaced bytes, or compare the same offsets only (faster).
- Limit the comparison with a start offset and length.
- Filter by difference type and step through results with Prev / Next.
- Stops after 100,000 differences.

**Source:** `src/model/compare.rs`, `src/ui/compare.rs`

</details>

<details>
<summary>🧮 Data inspector</summary>

- Reads the bytes at the cursor as Int8–Int64, UInt8–UInt64, Float32, Float64, binary and char.
- Switch between little and big endian.
- Click a value to copy it.

**Source:** `src/util.rs`, `src/ui/mod.rs`

</details>

<details>
<summary>📊 Entropy bar</summary>

- A colour strip and a graph show entropy across the whole file, based on samples of each block.
- The Regions list (below the Data inspector) labels zero fill, constant data, text or headers, dense data and compressed or random data.
- Zero gaps between high-entropy areas are flagged.
- Click the bar or a region to jump there.

**Source:** `src/ui/entropy.rs`

</details>

<details>
<summary>💽 Disks and disk images</summary>

- Open a physical drive or partition (`Ctrl+Shift+D`). **Windows only**, and requires running as Administrator.
- Open a disk image (`Ctrl+Shift+I`).
- Drives, partitions and images opened this way are **read only**.
- Choose a sector size: 512, 1024, 2048, 4096 or a custom multiple of 16. Sector headers appear when it divides evenly by the bytes per row.

**Source:** `src/model/disk.rs`, `src/ui/disk.rs`

</details>

<details>
<summary>📤 Export</summary>

- Export from a drive, partition or disk image (`Ctrl+Shift+E`).
- Save the selection or the whole source as `.bin` or hex `.txt`.
- Unreadable sectors can be filled with `00` and are reported.
- QDHex refuses to write output onto the drive being read.

**Source:** `src/ui/dialogs/export.rs`, `src/model/job.rs`

</details>

<details>
<summary>🎨 View and settings</summary>

- Themes: System, Light, Dark.
- Offsets in hex, decimal or octal.
- Text encodings: Windows (ANSI), UTF-8, DOS (OEM), Macintosh, EBCDIC.
- 1–64 bytes per row.
- Show Hex + Text, Hex only or Text only.
- Show or hide the Data inspector and entropy bar.
- View settings are remembered between sessions.

**Source:** `src/main.rs`, `src/ui/mod.rs`, `src/ui/widgets.rs`

</details>

## 🤝 Contributing & Support

> [!IMPORTANT]
> - Open an **Issue** to report bugs, suggest features or share feedback. Include steps to reproduce, expected behavior and error messages.
> - Submit a **Pull Request** with fixes, improvements or new features.
>
> ***If this project helps you, consider donating***
>
> <a href="https://www.paypal.com/paypalme/QDaiDev08">
>   <img src="https://img.shields.io/badge/Donate-PayPal-00457C?style=for-the-badge&logo=paypal&logoColor=white" alt="Donate with PayPal">
> </a>