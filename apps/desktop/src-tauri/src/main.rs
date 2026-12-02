// Sem console extra no Windows em versão final.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    cryptominer_hub_lib::run();
}
