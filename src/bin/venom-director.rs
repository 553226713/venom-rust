use std::{error::Error, io, net::SocketAddr, path::Path};

use venom::{
    asset_manager::AssetPublisher,
    director::{image_show, project_show, serve, video_show},
    model::Show,
    playback::PlaybackCommand,
    protocol::{CommandRequest, DEFAULT_ADDRESS, Request, Response, exchange},
};

mod project_commands;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let operation = args.next().unwrap_or_else(|| "help".into());
    let media = match operation.as_str() {
        "init-project" => return project_commands::init(args.collect()),
        "validate-project" => return project_commands::validate(args.collect()),
        "relink-asset" => return project_commands::relink(args.collect()),
        "import-assets" => return project_commands::import_assets(args.collect()),
        "collect-assets" => return project_commands::collect_assets(args.collect()),
        "verify-assets" => return project_commands::verify_assets(args.collect()),
        "clean-assets" => return project_commands::clean_assets(args.collect()),
        "publish-project" => return project_commands::publish(args.collect()),
        "publications" => return project_commands::publications(args.collect()),
        "activate-revision" => return project_commands::activate(args.collect()),
        "label-revision" => return project_commands::label(args.collect()),
        "prune-publications" => return project_commands::prune_publications(args.collect()),
        "serve-project" => {
            let path = args.next().ok_or("Missing project path")?;
            Some(project_show(Path::new(&path))?)
        }
        "serve-published" => {
            let path = args.next().ok_or("Missing project path")?;
            let publisher = AssetPublisher::new(Path::new(&path))?;
            let current = publisher
                .current()?
                .ok_or("No published revision exists for this project")?;
            eprintln!("Serving published revision {}", current.revision);
            Some((publisher.load_show(current.revision)?, Vec::new()))
        }
        "serve-revision" => {
            let path = args.next().ok_or("Missing project path")?;
            let revision = args.next().ok_or("Missing revision")?.parse()?;
            let publisher = AssetPublisher::new(Path::new(&path))?;
            eprintln!("Serving published revision {revision}");
            Some((publisher.load_show(revision)?, Vec::new()))
        }
        "serve-video" => {
            let path = args.next().ok_or("Missing MP4 path")?;
            let (show, filename) = video_show(Path::new(&path))?;
            Some((show, vec![filename]))
        }
        "serve-image" => {
            let image = args.next().ok_or("Missing image path")?;
            let duration = args
                .next()
                .ok_or("Missing image duration in seconds")?
                .parse()?;
            let (show, filename) = image_show(Path::new(&image), duration)?;
            Some((show, vec![filename]))
        }
        _ => None,
    };
    let command = match operation.as_str() {
        "serve" | "serve-video" | "serve-image" | "serve-project" | "serve-published"
        | "serve-revision" | "status" => None,
        "go" => Some(PlaybackCommand::Go),
        "jump-section" => Some(PlaybackCommand::JumpSection(
            args.next().ok_or("Missing section start frame")?.parse()?,
        )),
        "play" => Some(PlaybackCommand::Play),
        "pause" => Some(PlaybackCommand::Pause),
        "stop" => Some(PlaybackCommand::Stop),
        "seek" => Some(PlaybackCommand::Seek(
            args.next().ok_or("Missing frame")?.parse()?,
        )),
        "help" | "--help" | "-h" => {
            println!("venom-director serve [ADDRESS] [RUNNER_ID ...]");
            println!("venom-director serve-video MP4 [ADDRESS] [RUNNER_ID ...]");
            println!("venom-director serve-image IMAGE SECONDS [ADDRESS] [RUNNER_ID ...]");
            println!("venom-director init-project FILE [MP4 | IMAGE SECONDS]");
            println!("venom-director validate-project FILE");
            println!("venom-director relink-asset FILE ASSET_ID PATH");
            println!("venom-director import-assets FILE SOURCE...");
            println!("venom-director collect-assets FILE");
            println!("venom-director verify-assets FILE");
            println!("venom-director clean-assets FILE");
            println!("venom-director publish-project FILE");
            println!("venom-director publications FILE");
            println!("venom-director activate-revision FILE REVISION");
            println!("venom-director label-revision FILE REVISION LABEL");
            println!("venom-director prune-publications FILE KEEP");
            println!("venom-director serve-project FILE [ADDRESS] [RUNNER_ID ...]");
            println!("venom-director serve-published FILE [ADDRESS] [RUNNER_ID ...]");
            println!("venom-director serve-revision FILE REVISION [ADDRESS] [RUNNER_ID ...]");
            println!("venom-director status|play|pause|stop|go [ADDRESS]");
            println!("venom-director seek|jump-section FRAME [ADDRESS]");
            return Ok(());
        }
        _ => return Err(format!("Unknown operation: {operation}").into()),
    };
    let address: SocketAddr = args.next().as_deref().unwrap_or(DEFAULT_ADDRESS).parse()?;
    if operation == "serve" || media.is_some() {
        let mut nodes: Vec<_> = args.collect();
        if nodes.is_empty() {
            nodes.extend(["runner-a".into(), "runner-b".into()]);
        }
        let show = if let Some((show, filenames)) = media {
            for filename in filenames {
                eprintln!("Runner cache filename: {filename}");
            }
            if let Some(manifest) = &show.asset_manifest {
                eprintln!("Asset manifest: {}", manifest.digest);
            }
            show
        } else {
            Show::test_pattern()
        };
        return Ok(serve(address, nodes, show)?);
    }
    let status = exchange(address, &Request::Status)?;
    let response = if let Some(command) = command {
        let Response::Status {
            session,
            revision,
            accepted_sequence,
            ..
        } = status
        else {
            return Err("Director did not return its status".into());
        };
        let sequence = accepted_sequence
            .checked_add(1)
            .ok_or("Command sequence exhausted")?;
        exchange(
            address,
            &Request::Command(CommandRequest {
                session,
                revision,
                sequence,
                command,
            }),
        )?
    } else {
        status
    };
    if let Response::Rejected(message) = response {
        return Err(io::Error::other(message).into());
    }
    println!("{}", serde_json::to_string_pretty(&response)?);
    Ok(())
}
