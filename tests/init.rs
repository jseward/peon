use std::sync::Once;

static INIT: Once = Once::new();

pub fn init() {
    INIT.call_once(|| env_logger::builder().is_test(true).filter_level(log::LevelFilter::Trace).init());
}
