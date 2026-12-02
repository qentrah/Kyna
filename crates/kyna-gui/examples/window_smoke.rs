fn main() {
    let win = kyna_gui::window("Kyna Rust GUI smoke", 340, 180).unwrap();
    let layout = kyna_gui::column(win).unwrap();
    let input = kyna_gui::input(layout, "native Rust").unwrap();
    kyna_gui::text(layout, "Kyna callback test").unwrap();
    kyna_gui::after(600, move || {
        println!("GUI callback delivered: {}", kyna_gui::read(input).unwrap());
        kyna_gui::quit();
    })
    .unwrap();
    kyna_gui::run().unwrap();
}
