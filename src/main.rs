use std::{
    fs, io,
    path::{Path, PathBuf},
};

use clap::Parser;
use walkdir::WalkDir;

#[derive(Parser)]
#[command(version, arg_required_else_help = true)]
struct Args {
    /// Where to recurse down and find photos to copy from.
    /// Should be "E:\" or similar.
    #[arg(short, long)]
    source_root: PathBuf,

    /// Where to place the photos. Should be "D:\".
    #[arg(short, long)]
    destination_root: PathBuf,
}

static PHOTO_EXTENSIONS: &[&str] = &["jpg", "png", "jpeg", "heic"];

static SWEDISH_MONTH_NAMES: [&str; 12] = [
    "januari",
    "februari",
    "mars",
    "april",
    "maj",
    "juni",
    "juli",
    "augusti",
    "september",
    "oktober",
    "november",
    "december",
];

fn are_files_identical(a: &Path, b: &Path) -> bool {
    let Ok(ma) = a.metadata() else {
        return false;
    };
    let Ok(mb) = b.metadata() else {
        return false;
    };
    if ma.len() != mb.len() {
        return false;
    }

    let Ok(read_a) = fs::read(a) else {
        return false;
    };

    let Ok(read_b) = fs::read(b) else {
        return false;
    };
    read_a == read_b
}

fn copy_file(source_path: &Path, destination_path: &Path, num_new_photos: &mut usize) {
    if let Err(e) = fs::copy(source_path, destination_path) {
        match e.kind() {
            io::ErrorKind::PermissionDenied => (),
            e => {
                println!(
                    "Error {:?} for '{}' -> '{}'",
                    e,
                    source_path.display(),
                    destination_path.display(),
                );
            }
        }
    } else {
        *num_new_photos += 1;
    }
}

fn main() {
    let Args {
        source_root,
        destination_root,
    } = Args::parse();

    let mut num_new_photos = 0;
    let mut num_already_exist_photos = 0;

    for source_path in WalkDir::new(&source_root)
        .into_iter()
        .filter_map(|e| e.ok().map(|e| e.into_path()))
    {
        if !(source_path.is_file()
            && source_path
                .extension()
                .is_some_and(|ext| PHOTO_EXTENSIONS.contains(&ext.to_str().unwrap())))
        {
            continue;
        }

        let Ok(source_file_metadata) = source_path.metadata() else {
            continue;
        };

        let Some(source_file_created) = source_file_metadata
            .created()
            .ok()
            .and_then(|c| jiff::Zoned::try_from(c).ok())
        else {
            continue;
        };

        let month_name = SWEDISH_MONTH_NAMES[(source_file_created.month() - 1) as usize];
        let month_directory_str = format!(
            "({:02}) {} {}",
            source_file_created.month(),
            month_name,
            source_file_created.year()
        );

        let destination_parent = destination_root
            .join(source_file_created.year().to_string())
            .join(month_directory_str);

        let destination_path = destination_parent.join(source_path.file_name().unwrap());

        if !destination_parent.exists()
            && let Err(e) = fs::create_dir_all(&destination_parent)
        {
            println!(
                "Error {:?} creating parent '{}'",
                e,
                destination_parent.display()
            );
            continue;
        }

        if !destination_path.exists() {
            // definitely new photo!
            copy_file(&source_path, &destination_path, &mut num_new_photos);
        }

        if are_files_identical(&destination_path, &source_path) {
            // no need to copy, same
            num_already_exist_photos += 1;
            continue;
        }

        println!(
            "'{}' already exists but is different from source '{}'",
            destination_path.display(),
            source_path.display()
        );

        let destination_path = destination_parent
            .join(format!(
                "{}_{}",
                source_path.file_stem().unwrap().to_str().unwrap(),
                source_file_created.timestamp()
            ))
            .with_extension(source_path.extension().unwrap());

        copy_file(&source_path, &destination_path, &mut num_new_photos);
    }

    println!(
        "Finished copying from '{}' to '{}'",
        source_root.display(),
        destination_root.display()
    );
    println!(
        "{} new photos copied, {} already existed.",
        num_new_photos, num_already_exist_photos
    );
}
