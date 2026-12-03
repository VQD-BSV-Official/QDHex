## ***Developed by Vũ Quang Đại / <QDai.Dev08@gmail.com>***
 > [!IMPORTANT]
> This software was built by me, at no cost and without outside support. Please respect the effort behind it.
> **Do not copy the code and pass it off as your own**, e.g. by replacing **Author & Developed by: Vu Quang Dai** with your name. It is open source and you may modify it, but credit is required.

- ✍️ ~70% hand-written; the remaining ~30% used AI only to simplify the code
- ⏱️ Many mistakes and countless hours went into getting it right
- 🎯 Planned to continue up to **v2.0.0**, then stop (limited funding, research is time-consuming)

***If this project helps you, consider donating:***

<p align="center">
  <img src="https://github.com/user-attachments/assets/e44b917f-01d5-4df4-af07-17703e9b553f" alt="BIDV QR" width="200">
  <img src="https://github.com/user-attachments/assets/4dbc8764-1209-4233-87db-5cf78c9e8cf7" alt="PayPal Image" width="230"/> <br><br>

  <a href="https://www.paypal.com/paypalme/QDaiDev08">
    <img src="https://img.shields.io/badge/Donate-PayPal-00457C?style=for-the-badge&logo=paypal&logoColor=white" alt="PayPal">
  </a>
</p>


[![Rust](https://img.shields.io/badge/Rust-1.100-orange?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![egui](https://img.shields.io/badge/egui-GUI-blue?style=for-the-badge&logo=egui&logoColor=white)](https://github.com/emilk/egui)



## Project Structure
<p align="center">
  <img src="./logo/QDHex-No.png" width="79">
  <img src="./logo/QDHex2-No.png" width="79">
</p>

<p align="center">
  <img src="./img/mockup.png">
</p>



| Unknown Byte Search |
|:---:|
| <img src="./img/find.png" width="300"> |




```text
QDHex/
│
├── build.rs                   # Build script
├── Cargo.lock, Cargo.toml     # Dependencies and configuration
├── LICENSE, README.md         # License and documentation
│
├── icons/                     # UI icons
├── logo/                      # Project logos
│
└── src/                       # Main source code
    ├── main.rs                # Entry point, window initialization, and load_icon
    ├── app.rs                 # App struct and tab management (add/close/save_as/save_all)
    ├── util.rs                # Utilities: read/write, number parsing, encoding, inspect
    │
    ├── model/                 # Data and business logic (no UI rendering)
    │   ├── mod.rs             # Re-exports Tab, Op, Pat, etc. for concise imports
    │   ├── tab.rs             # Tab struct, open/save, byte reading, jump, copy/paste
    │   ├── edit.rs            # Dels, Op, Seg, Loc, Src + apply/undo/redo/relay/delete
    │   ├── find.rs            # Pat, FindRes, FindDlg + scan/find_next/find_prev/find_all
    │   └── disk.rs            # Part, Drive, guess_ss, mbr_name, gpt_name
    │
    └── ui/                    # UI rendering only
        ├── mod.rs             # eframe::App::update, main panel composition
        ├── widgets.rs         # tbtn, vsep, mi, msep, mt, rtab, bar_frame, THEMES
        ├── grid.rs            # Hex grid rendering
        ├── blk.rs             # Select Block dialog
        └── disk.rs            # Disk dialogs (DiskDlg, SecDlg)

```










## Contributing

Want to help improve **QDHex**? Contributions are welcome!

- Open an **Issue** to report bugs, suggest features, or share feedback.
- Submit a **Pull Request** with bug fixes, improvements, or new features.
- Include relevant details such as steps to reproduce the issue, expected behavior, and error messages.

All contributions, suggestions, and feedback are greatly appreciated.
Thank you for supporting **QDHex**!