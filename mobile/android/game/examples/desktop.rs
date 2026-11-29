//! The phone demo on the desktop, for trying it without a phone.

fn main() -> Result<(), vnce::vnce_runtime::RunError> {
    let mut config = vnce::vnce_runtime::RunConfig {
        update_rate: 15,
        ..vnce::vnce_runtime::RunConfig::default()
    };
    config.terminal.mouse_capture = true;
    vnce::run(&mut vnce_mobile_demo::Demo::new(), config)
}
