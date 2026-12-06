// Windows kiadásban ne nyíljon külön konzolablak
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    vistec_desktop_lib::run()
}
