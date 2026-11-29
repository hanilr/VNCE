//! The phone demo on the desktop, for trying it without a phone.

fn main() -> Result<(), vnce::runtime::RunError> {
    let mut config = vnce::runtime::RunConfig::default().with_update_rate(15);
    config.terminal.mouse_capture = true;
    vnce::run(&mut vnce_mobile_demo::Demo::new(), config)
}
