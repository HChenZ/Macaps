use std::path::PathBuf;
use tracing_appender::non_blocking::{NonBlockingBuilder, WorkerGuard};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

pub fn log_dir() -> PathBuf {
    let local_app_data =
        std::env::var("LOCALAPPDATA").expect("LOCALAPPDATA environment variable not found.");
    PathBuf::from(local_app_data).join("macaps").join("logs")
}

pub fn init_logging() -> WorkerGuard {
    let log_directory = log_dir();
    std::fs::create_dir_all(&log_directory).expect("Failed to create log directory.");

    let file_appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("macaps")
        .filename_suffix("log")
        .max_log_files(5)
        .build(&log_directory)
        .expect("Failed to initialize log file appender.");

    let (non_blocking, _guard) = NonBlockingBuilder::default()
        .buffered_lines_limit(1024) // 32KB
        .thread_name("macaps-log")
        .finish(file_appender);

    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")))
        .with(
            fmt::layer()
                .with_timer(fmt::time::LocalTime::rfc_3339())
                .with_writer(non_blocking)
                .with_file(true)
                .with_line_number(true)
                .with_ansi(false),
        )
        .init();

    _guard
}
