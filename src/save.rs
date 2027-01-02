//! A saved game: what it holds, how it is written, and the folder where all of them are kept.
//!
//! The ground, the plants and the weather are not written, because they always come out the same from
//! the planet, the place of the start and the time that has passed. A save only holds these, and where
//! the player has been. That keeps it small, and it can still be read when the rules of the world have
//! changed. What the player does to the world will be written here too, by its place on the planet.

use crate::world::Direction;
use std::{
    collections::BTreeSet,
    fmt::{Display, Write as _},
    fs,
    io::{Error, ErrorKind, Result as Done, Write as _},
    path::PathBuf,
    str::FromStr,
    time::SystemTime,
};

/// The way in which saves are written. It only goes up when an older game could not understand a new
/// save: a new line that the older game may leave aside does not count.
pub const FORMAT: u16 = 1;
const TITLE: &str = "Swarm game ";
const END: &str = "end = ";

/// Why a save cannot be opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// A part of it is missing or wrong.
    Damaged,
    /// A later version of the game has written it.
    Newer,
}

/// The ground moved along with the player, and the weather became that of another place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trip {
    /// Hours since the start of the game.
    pub hour: u32,
    /// Where the player was, in columns from the middle of the planet.
    pub at: (i32, i32),
    /// Levels from the sea to level 0 of the new ground.
    pub base: i16,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Save {
    /// The seed of the planet, or none for the Earth.
    pub seed: Option<u16>,
    /// The address of the start: the tile, the cell of its region and the cell of its district.
    pub start: [Direction; 3],
    /// Hours since the start of the game, and the part of the present one.
    pub hours: u32,
    pub part: f32,
    /// Years that the plants have lived through.
    pub years: i16,
    /// Where the player is, in columns from the middle of the planet and in levels above the sea.
    pub at: (i32, i32),
    pub level: i16,
    pub steps: u64,
    /// Eighths of a turn of the camera to the right, and how close it is.
    pub turns: u8,
    pub zoom: f32,
    /// Seconds of play.
    pub played: u32,
    /// A number that tells whether the ground around the player is still the same.
    pub land: u64,
    /// What the list of games says about it.
    pub title: String,
    pub trips: Vec<Trip>,
}

/// A number that changes with any part of a text.
fn sum(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |sum: u64, byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Puts the first and the last line around the others. The last one tells whether all are there.
pub fn seal(format: u16, body: &str) -> String {
    let text = format!("{TITLE}{format}\n{body}");
    let end = sum(&text);
    format!("{text}{END}{end}\n")
}

/// Numbers with a space between them.
fn join<T: Display>(values: &[T]) -> String {
    let values: Vec<String> = values.iter().map(T::to_string).collect();
    values.join(" ")
}

/// Exactly as many numbers as are asked for.
fn split<T: FromStr, const N: usize>(text: &str) -> Option<[T; N]> {
    let values: Option<Vec<T>> = text.split(' ').map(|v| v.parse().ok()).collect();
    values?.try_into().ok()
}

fn number<T: FromStr>(text: &str) -> Option<T> {
    text.parse().ok()
}

impl Save {
    pub fn write(&self) -> String {
        seal(FORMAT, &self.body())
    }

    /// One line for each thing.
    pub fn body(&self) -> String {
        let planet = self
            .seed
            .map_or_else(|| "Earth".to_owned(), |seed| seed.to_string());
        let start = self.start.map(|(x, y)| format!("{x} {y}"));
        let mut text = String::new();
        for (name, value) in [
            ("title", self.title.replace('\n', " ")),
            ("planet", planet),
            ("start", join(&start)),
            ("hours", self.hours.to_string()),
            ("part", self.part.to_string()),
            ("years", self.years.to_string()),
            ("place", join(&<[i32; 2]>::from(self.at))),
            ("level", self.level.to_string()),
            ("steps", self.steps.to_string()),
            ("turns", self.turns.to_string()),
            ("zoom", self.zoom.to_string()),
            ("played", self.played.to_string()),
            ("land", self.land.to_string()),
        ] {
            text.push_str(&format!("{name} = {value}\n"));
        }
        for Trip { hour, at, base } in &self.trips {
            let (east, south) = at;
            // Writing to a text never fails.
            writeln!(text, "trip = {hour} {east} {south} {base}").unwrap_or_default();
        }
        text
    }

    pub fn read(text: &str) -> Result<Self, Fault> {
        let (first, _) = text.split_once('\n').ok_or(Fault::Damaged)?;
        let format: Option<u16> = first.strip_prefix(TITLE).and_then(number);
        let format = format.ok_or(Fault::Damaged)?;
        if format > FORMAT {
            return Err(Fault::Newer);
        }
        let (body, end) = text.rsplit_once(END).ok_or(Fault::Damaged)?;
        if end != format!("{}\n", sum(body)) {
            return Err(Fault::Damaged);
        }
        Self::parse(body).ok_or(Fault::Damaged)
    }

    /// Reads the lines. Those with an unknown name come from a later version, and do not matter.
    fn parse(body: &str) -> Option<Self> {
        let lines = || body.lines().filter_map(|line| line.split_once(" = "));
        let line = |name: &str| lines().find(|(own, _)| *own == name).map(|(_, v)| v);
        let planet = line("planet")?;
        let start: [i16; 6] = split(line("start")?)?;
        let [tile, region, district] = [0, 2, 4].map(|from| {
            let pair = start.get(from..)?;
            Some((*pair.first()?, *pair.get(1)?))
        });
        let mut trips = Vec::new();
        for (_, value) in lines().filter(|(name, _)| *name == "trip") {
            let (hour, rest) = value.split_once(' ')?;
            let (at, base) = rest.rsplit_once(' ')?;
            trips.push(Trip {
                hour: number(hour)?,
                at: split(at)?.into(),
                base: number(base)?,
            });
        }
        Some(Self {
            seed: if planet == "Earth" {
                None
            } else {
                Some(number(planet)?)
            },
            start: [tile?, region?, district?],
            hours: number(line("hours")?)?,
            part: number(line("part")?)?,
            years: number(line("years")?)?,
            at: split(line("place")?)?.into(),
            level: number(line("level")?)?,
            steps: number(line("steps")?)?,
            turns: number(line("turns")?)?,
            zoom: number(line("zoom")?)?,
            played: number(line("played")?)?,
            land: number(line("land")?)?,
            title: line("title")?.to_owned(),
            trips,
        })
    }
}

/// A game in the list.
pub struct Entry {
    pub name: String,
    pub game: Result<Save, Fault>,
    /// When it was written.
    pub when: SystemTime,
}

/// The folder of the games. Each one has a file, and the one that was there before.
#[derive(Clone)]
pub struct Library {
    folder: PathBuf,
}

const NOW: &str = "swarm";
const BEFORE: &str = "old";
const NEXT: &str = "new";

impl Library {
    pub const fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn path(&self, name: &str, kind: &str) -> PathBuf {
        self.folder.join(format!("{name}.{kind}"))
    }

    /// Where a game is written.
    pub fn file(&self, name: &str) -> PathBuf {
        self.path(name, NOW)
    }

    /// A name for a new game, after the present second.
    pub fn name(&self) -> String {
        let clock = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let from = clock.unwrap_or_default().as_secs();
        let free = |second: &u64| {
            let name = second.to_string();
            [NOW, BEFORE]
                .iter()
                .all(|kind| !self.path(&name, kind).exists())
        };
        (from..=u64::MAX).find(free).unwrap_or(from).to_string()
    }

    fn open(&self, name: &str, kind: &str) -> Result<Save, Fault> {
        let text = fs::read_to_string(self.path(name, kind));
        Save::read(&text.map_err(|_| Fault::Damaged)?)
    }

    /// A game, and whether it is the copy from before because the last one is damaged.
    pub fn get(&self, name: &str) -> Result<(Save, bool), Fault> {
        match self.open(name, NOW) {
            Ok(save) => Ok((save, false)),
            Err(Fault::Newer) => Err(Fault::Newer),
            Err(Fault::Damaged) => self.open(name, BEFORE).map(|save| (save, true)),
        }
    }

    /// Writes a game. The one that was there stays until the new one is known to be whole.
    pub fn put(&self, name: &str, save: &Save) -> Done<()> {
        fs::create_dir_all(&self.folder)?;
        let next = self.path(name, NEXT);
        let mut file = fs::File::create(&next)?;
        file.write_all(save.write().as_bytes())?;
        file.sync_all()?;
        drop(file);
        if self.open(name, NEXT).as_ref() != Ok(save) {
            return Err(Error::new(ErrorKind::InvalidData, "the save is not whole"));
        }
        // A damaged file must not take the place of a good copy.
        if self.open(name, NOW).is_ok() {
            fs::rename(self.file(name), self.path(name, BEFORE))?;
        }
        fs::rename(next, self.file(name))
    }

    /// Takes a game away for good.
    pub fn remove(&self, name: &str) {
        for kind in [NOW, BEFORE, NEXT] {
            // What is not there needs not be removed.
            fs::remove_file(self.path(name, kind)).unwrap_or_default();
        }
    }

    /// All the games, the last one first.
    pub fn list(&self) -> Vec<Entry> {
        let Ok(files) = fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let names: BTreeSet<String> = files
            .filter_map(|file| {
                let path = file.ok()?.path();
                let kind = path.extension()?.to_str()?;
                let known = [NOW, BEFORE].contains(&kind);
                known.then(|| path.file_stem()?.to_str().map(str::to_owned))?
            })
            .collect();
        let mut games: Vec<Entry> = names
            .into_iter()
            .map(|name| {
                let time = |kind| fs::metadata(self.path(&name, kind))?.modified();
                let when = time(NOW).or_else(|_| time(BEFORE));
                Entry {
                    game: self.get(&name).map(|(save, _)| save),
                    when: when.unwrap_or(SystemTime::UNIX_EPOCH),
                    name,
                }
            })
            .collect();
        games.sort_by(|a, b| (b.when, &b.name).cmp(&(a.when, &a.name)));
        games
    }
}
