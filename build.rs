fn main() {
    let mut res = winres::WindowsResource::new();
    res.set_icon("./assets/logo/qdhex.ico");

    res.set("FileDescription", "Hex Editor Tool");
    res.set("ProductName", "QDHex");

    res.set("LegalCopyright", "Copyright (c) 2026 Vũ Quang Đại");
    res.set("Comments", "Author: Vũ Quang Đại | Email: QDai.Dev08@gmail.com");

    res.compile().expect("Resource compilation failed");
}

