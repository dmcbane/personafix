mod book;
mod corrections;
mod db;
mod error;
mod names;
mod xml;

use std::path::PathBuf;

use clap::Parser;

use error::MigrateResult;
use personafix_data::catalog;

#[derive(Parser)]
#[command(name = "personafix-migrate")]
#[command(about = "Migrate Chummer XML game data to personafix SQLite format")]
struct Cli {
    /// Path to ChummerGenSR4 data directory (e.g. vendor/ChummerGenSR4/bin/data)
    #[arg(long)]
    sr4_path: Option<PathBuf>,

    /// Path to corrections of the SR4 data made with the user's own books
    /// (e.g. vendor/sr4-book/corrections)
    #[arg(long, requires = "sr4_path")]
    sr4_corrections: Option<PathBuf>,

    /// Path to Chummer5a data directory (e.g. vendor/chummer5a/Chummer/data)
    #[arg(long)]
    sr5_path: Option<PathBuf>,

    /// Path to corrections of the SR5 data, and to what it lacks, made with the user's own books
    /// (e.g. vendor/sr5-book/corrections)
    #[arg(long, requires = "sr5_path")]
    sr5_corrections: Option<PathBuf>,

    /// Path to Chummer6e data directory (e.g. vendor/chummer6e/Chummer/data)
    #[arg(long)]
    sr6_path: Option<PathBuf>,

    /// Path to the SR6 entries extracted from the user's own books (e.g. vendor/sr6-book)
    #[arg(long)]
    sr6_book_path: Option<PathBuf>,

    /// Output SQLite database path
    #[arg(long, default_value = "game_data.db")]
    output: PathBuf,
}

#[tokio::main]
async fn main() -> MigrateResult<()> {
    let cli = Cli::parse();

    if cli.sr4_path.is_none()
        && cli.sr5_path.is_none()
        && cli.sr6_path.is_none()
        && cli.sr6_book_path.is_none()
    {
        return Err(error::MigrateError::Other(
            "At least one of --sr4-path, --sr5-path, --sr6-path or --sr6-book-path must be provided".to_string(),
        ));
    }

    let mut datasets = Vec::new();

    if let Some(ref sr5_path) = cli.sr5_path {
        println!("Parsing SR5 data from: {}", sr5_path.display());
        let data = xml::sr5::parse_sr5(sr5_path)?;
        println!(
            "  SR5: {} books, {} metatypes, {} skills, {} qualities, {} weapons, {} armor, {} augmentations, {} spells, {} adept powers, {} complex forms, {} vehicles",
            data.books.len(),
            data.metatypes.len(),
            data.skills.len(),
            data.qualities.len(),
            data.weapons.len(),
            data.armor.len(),
            data.augmentations.len(),
            data.spells.len(),
            data.adept_powers.len(),
            data.complex_forms.len(),
            data.vehicles.len(),
        );
        datasets.push(data);
    }

    if let Some(ref sr4_path) = cli.sr4_path {
        println!("Parsing SR4 data from: {}", sr4_path.display());
        let data = xml::sr4::parse_sr4(sr4_path)?;
        println!(
            "  SR4: {} books, {} metatypes, {} skills, {} qualities, {} weapons, {} armor, {} augmentations, {} spells, {} vehicles",
            data.books.len(),
            data.metatypes.len(),
            data.skills.len(),
            data.qualities.len(),
            data.weapons.len(),
            data.armor.len(),
            data.augmentations.len(),
            data.spells.len(),
            data.vehicles.len(),
        );
        datasets.push(data);
    }

    println!("Seeding database: {}", cli.output.display());
    db::seed(&cli.output, &datasets).await?;

    let filter = catalog::Filter::Everything;
    for (edition, path, corrections, without) in [
        (
            "SR4",
            &cli.sr4_path,
            &cli.sr4_corrections,
            "Some qualities, powers and ware will have no effect, and there are no opponents.",
        ),
        (
            "SR5",
            &cli.sr5_path,
            &cli.sr5_corrections,
            "There are no opponents.",
        ),
    ] {
        let Some(path) = path else { continue };
        let mut loaded = catalog::load_dir(path, filter)?;
        for warning in &loaded.warnings {
            eprintln!("  warning: {warning}");
        }
        if let Some(dir) = corrections {
            match corrections::apply_dir(dir, &mut loaded.items)? {
                Some(done) => println!("  {edition} corrections: {done}"),
                None => eprintln!(
                    "  warning: no {edition} corrections in {}. {without}",
                    dir.display()
                ),
            }
        }
        println!("  {edition} catalogue: {} items", loaded.items.len());
        db::seed_catalog(&cli.output, edition, &loaded.items).await?;
        for (file, language) in names::files(path)? {
            let read = names::read_file(&file, &loaded.items)?;
            println!(
                "  {edition} names in {language}: {} differ from English, {} are the same, {} aren't there; \
                 {} for entries renamed since, {} not clear",
                read.named, read.same, read.missing, read.renamed, read.unclear
            );
            if !read.strangers.is_empty() {
                let kinds = read.strangers.iter().map(|(kind, n)| format!("{kind} {n}"));
                let kinds: Vec<_> = kinds.collect();
                println!("    for nothing in the data: {}", kinds.join(", "));
            }
            db::seed_names(&cli.output, edition, language, &read.names).await?;
        }
    }
    seed_sr6(&cli).await?;
    println!("Done.");

    Ok(())
}

/// Seed the Chummer fork's few SR6 entries together with those from the user's books.
async fn seed_sr6(cli: &Cli) -> MigrateResult<()> {
    let mut items = Vec::new();
    if let Some(path) = &cli.sr6_path {
        let loaded = catalog::load_dir(path, catalog::Filter::SixthEditionOnly)?;
        for warning in &loaded.warnings {
            eprintln!("  warning: {warning}");
        }
        items = loaded.items;
    }
    if let Some(path) = &cli.sr6_book_path {
        match book::load_dir(path)? {
            Some(from_book) => {
                println!("  SR6 books: {} entries", from_book.len());
                let merged = book::merge(items, from_book);
                println!("  SR6 books: replaced {} fork entries", merged.replaced);
                for entry in &merged.not_in_book {
                    println!("  SR6 books: kept, not found in the books: {entry}");
                }
                items = merged.items;
            }
            None => eprintln!(
                "  warning: no SR6 book data in {}; run `make extract-sr6-book` to create it. \
                 Carrying on without it.",
                path.display()
            ),
        }
    }
    if items.is_empty() {
        return Ok(());
    }
    println!("  SR6 catalogue: {} items", items.len());
    db::seed_catalog(&cli.output, "SR6", &items).await
}
