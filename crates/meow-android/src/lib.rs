pub mod apps;
pub mod device;
pub mod executor;
pub mod shell;

pub use device::DeviceStatusSnapshot;
pub use executor::execute_android_intent;
pub use shell::{has_root, run_shell_command, ShellOutput};
