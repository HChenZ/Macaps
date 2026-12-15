use std::io;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum LongPressThreshold {
    Ms250 = 250,
    Ms300 = 300,
    Ms350 = 350,
    Ms400 = 400,
}

impl LongPressThreshold {
    pub const DEFAULT: Self = Self::Ms300;

    pub const ALL: [Self; 4] = [Self::Ms250, Self::Ms300, Self::Ms350, Self::Ms400];

    pub const fn as_millis(self) -> u32 {
        self as u32
    }

    fn from_millis(value: u32) -> Option<Self> {
        match value {
            250 => Some(Self::Ms250),
            300 => Some(Self::Ms300),
            350 => Some(Self::Ms350),
            400 => Some(Self::Ms400),
            _ => None,
        }
    }
}

pub fn load_long_press_threshold() -> LongPressThreshold {
    let path = match settings_dir() {
        Ok(path) => path,
        Err(error) => {
            tracing::warn!("Failed to locate settings file: {error}");
            return LongPressThreshold::DEFAULT;
        }
    };

    match std::fs::read_to_string(&path) {
        Ok(contents) => match parse_threshold(&contents) {
            Some(threshold) => threshold,
            None => {
                tracing::warn!(
                    "Invalid hold threshold in {}. Using the default.",
                    path.display()
                );
                LongPressThreshold::DEFAULT
            }
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            if let Err(save_error) = save_long_press_threshold(LongPressThreshold::DEFAULT) {
                tracing::warn!(
                    "Failed to create settings file {}: {save_error}",
                    path.display()
                );
            }
            LongPressThreshold::DEFAULT
        }
        Err(error) => {
            tracing::warn!(
                "Failed to read settings file {}: {error}. Using the default.",
                path.display()
            );
            LongPressThreshold::DEFAULT
        }
    }
}

pub fn save_long_press_threshold(threshold: LongPressThreshold) -> io::Result<()> {
    let path = settings_dir()?;
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "Settings directory not found")
    })?;

    std::fs::create_dir_all(parent)?;
    std::fs::write(path, format!("{}\n", threshold.as_millis()))
}

fn parse_threshold(contents: &str) -> Option<LongPressThreshold> {
    contents
        .trim()
        .parse::<u32>()
        .ok()
        .and_then(LongPressThreshold::from_millis)
}

fn settings_dir() -> io::Result<PathBuf> {
    let local_app_data = std::env::var_os("LOCALAPPDATA").ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "LOCALAPPDATA environment variable not found.",
        )
    })?;

    Ok(PathBuf::from(local_app_data)
        .join("macaps")
        .join("settings")
        .join("settings.txt"))
}
