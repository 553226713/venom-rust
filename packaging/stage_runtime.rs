use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process,
    time::{SystemTime, UNIX_EPOCH},
};

const LIBRARIES: [&str; 5] = ["avcodec", "avformat", "avutil", "swresample", "swscale"];
const USAGE: &str =
    "Usage: stage_runtime <linux|windows> <bin-dir> <ffmpeg-sdk> <ffmpeg-notice> <output-dir>";

#[derive(Clone, Copy)]
enum Platform {
    Linux,
    Windows,
}

impl Platform {
    fn programs(self) -> [&'static str; 3] {
        match self {
            Self::Linux => ["venom-director", "venom-runner", "venom-producer"],
            Self::Windows => [
                "venom-director.exe",
                "venom-runner.exe",
                "venom-producer.exe",
            ],
        }
    }

    fn libraries(self, sdk: &Path) -> io::Result<Vec<PathBuf>> {
        let directory = sdk.join(match self {
            Self::Linux => "lib",
            Self::Windows => "bin",
        });
        let files: Vec<_> = fs::read_dir(&directory)?
            .map(|file| file.map(|item| item.path()))
            .collect::<io::Result<_>>()?;

        LIBRARIES
            .iter()
            .map(|library| {
                let prefix = match self {
                    Self::Linux => format!("lib{library}.so."),
                    Self::Windows => format!("{library}-"),
                };
                let suffix = match self {
                    Self::Linux => "",
                    Self::Windows => ".dll",
                };
                let mut matches = files.iter().filter(|path| {
                    path.is_file()
                        && path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .and_then(|name| name.strip_prefix(&prefix))
                            .and_then(|version| version.strip_suffix(suffix))
                            .is_some_and(|version| {
                                !version.is_empty()
                                    && version.bytes().all(|byte| byte.is_ascii_digit())
                            })
                });
                match (matches.next(), matches.next()) {
                    (Some(path), None) => Ok(path.clone()),
                    _ => Err(io::Error::other(format!(
                        "Expected one shared {library} runtime in {}",
                        directory.display()
                    ))),
                }
            })
            .collect()
    }
}

fn stage(
    platform: Platform,
    bin_dir: &Path,
    sdk: &Path,
    notice: &Path,
    output: &Path,
) -> io::Result<()> {
    let libraries = platform.libraries(sdk)?;
    let programs = platform.programs();
    for source in programs
        .iter()
        .map(|name| bin_dir.join(name))
        .chain([notice.into()])
    {
        if !source.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Expected a file at {}", source.display()),
            ));
        }
    }
    if output.symlink_metadata().is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("Output already exists at {}", output.display()),
        ));
    }
    let parent = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let staging = parent.join(format!(".venom-stage-{}-{nonce}", process::id()));
    fs::create_dir(&staging)?;
    let result = (|| -> io::Result<()> {
        let library_dir = match platform {
            Platform::Linux => {
                let directory = staging.join("lib");
                fs::create_dir(&directory)?;
                directory
            }
            Platform::Windows => staging.clone(),
        };
        for program in programs {
            fs::copy(bin_dir.join(program), staging.join(program))?;
        }
        for library in libraries {
            fs::copy(&library, library_dir.join(library.file_name().unwrap()))?;
        }
        fs::create_dir(staging.join("licenses"))?;
        fs::copy(notice, staging.join("licenses/FFmpeg.txt"))?;
        fs::write(
            staging.join("licenses/Inter-OFL.txt"),
            include_bytes!("../src/ui/producer/fonts/OFL.txt"),
        )?;
        fs::rename(&staging, output)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(staging);
    }
    result
}

fn run() -> io::Result<()> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    if arguments.len() == 1 && matches!(arguments[0].to_str(), Some("-h" | "--help")) {
        println!("{USAGE}");
        return Ok(());
    }
    let [platform, bin_dir, sdk, notice, output] = arguments.as_slice() else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, USAGE));
    };
    let platform = match platform.to_str() {
        Some("linux") => Platform::Linux,
        Some("windows") => Platform::Windows,
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, USAGE)),
    };
    stage(
        platform,
        bin_dir.as_ref(),
        sdk.as_ref(),
        notice.as_ref(),
        output.as_ref(),
    )
}

fn main() -> process::ExitCode {
    match run() {
        Ok(()) => process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Staging failed: {error}");
            process::ExitCode::FAILURE
        }
    }
}
