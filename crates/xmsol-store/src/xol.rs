//! Importer for legacy `.xol` player files written by the C++ XM Solitaire.
//!
//! # Binary layout (all little-endian, 32-bit MSVC default packing)
//!
//! Header, `sizeof(TplayerFileHeader) == 64`:
//!
//! | off | size | field |
//! |----:|-----:|-------|
//! | 0   | 11   | `text` = `"XMSolitaire"` (no NUL) |
//! | 11  | 1    | `Nsection` (3) |
//! | 12  | 2    | `version` (1) |
//! | 14  | 2    | `headerLen` (64) |
//! | 16  | 4x4  | name section: `offset, len, num, struct` (struct = 2) |
//! | 32  | 4x4  | log section: `offset, len, num, struct` (struct = 20) |
//! | 48  | 4x4  | save section: `offset, len, num, struct` (struct = 4) |
//!
//! Name record: `u8 len` (UTF-16 code units, <= 255), `nameStruct-1` further
//! bytes (zero), then `len` UTF-16LE code units. A name's id is its index.
//!
//! Log record `TgameStatRec` (20 bytes, stride = `logStruct`): `u32 seed @0`,
//! `u32 date @4` (unix seconds), `u16 nameId @8`, `u16 time @10`,
//! `u16 moves @12`, `u8 won @14`, `wrongMove @15`, `redeal @16`, `undo @17`,
//! `unhide @18`, `done @19`.
//!
//! Save record: one log-style stat record (`logStruct` bytes), `u32 n`, then
//! `n` x `TsavedMoveRec` (4 bytes, stride `saveStruct`): `src, dest, ind,
//! moveRel`.

use crate::error::{Result, StoreError};
use crate::profile::{GameRecord, Profile, SavedGame, SavedMove};
use time::OffsetDateTime;

const MAGIC: &[u8; 11] = b"XMSolitaire";
const HEADER_LEN: usize = 64;
const STAT_LEN: usize = 20;
const MOVE_LEN: usize = 4;
/// Same sanity cap as `MAXMEM` in save.cpp.
const MAXMEM: u32 = 50_000_000;

/// What the importer had to skip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportReport {
    /// Log records whose name id was out of range (ignored, as `readStat` does).
    pub skipped_log_records: usize,
    /// Saved positions dropped (bad name id).
    pub skipped_saves: usize,
    /// The save section was inconsistent/truncated; reading stopped early
    /// (the original also stops at the first inconsistency).
    pub save_section_truncated: bool,
}

fn corrupt<T>(msg: impl Into<String>) -> Result<T> {
    Err(StoreError::CorruptXol(msg.into()))
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

struct Section {
    offset: u32,
    len: u32,
    num: u32,
    stride: u32,
}

impl Section {
    fn read(h: &[u8], at: usize) -> Section {
        Section {
            offset: u32_at(h, at),
            len: u32_at(h, at + 4),
            num: u32_at(h, at + 8),
            stride: u32_at(h, at + 12),
        }
    }
    fn slice<'a>(&self, file: &'a [u8], what: &str) -> Result<&'a [u8]> {
        let start = self.offset as u64;
        let end = start + self.len as u64;
        if end > file.len() as u64 {
            return corrupt(format!(
                "{what} section [{start}..{end}) exceeds file size {}",
                file.len()
            ));
        }
        Ok(&file[start as usize..end as usize])
    }
}

fn read_stat(b: &[u8], names: &[String]) -> Option<GameRecord> {
    // `b` has at least STAT_LEN bytes.
    let id = u16_at(b, 8) as usize;
    let game = names.get(id)?.clone();
    Some(GameRecord {
        game,
        seed: u32_at(b, 0),
        date: OffsetDateTime::from_unix_timestamp(u32_at(b, 4) as i64)
            .unwrap_or(OffsetDateTime::UNIX_EPOCH),
        time: u16_at(b, 10),
        moves: u16_at(b, 12),
        won: b[14] != 0,
        wrong_move: b[15],
        redeal: b[16],
        undo: b[17],
        unhide: b[18],
        done: b[19],
    })
}

/// Parse a legacy `.xol` file. Never panics; structural problems return
/// [`StoreError::CorruptXol`] / [`StoreError::BadFormat`].
pub fn import_xol(bytes: &[u8]) -> Result<Profile> {
    import_xol_with_report(bytes).map(|(p, _)| p)
}

/// Read and import a `.xol` file from disk.
pub fn import_xol_file(path: impl AsRef<std::path::Path>) -> Result<Profile> {
    let path = path.as_ref();
    let bytes = std::fs::read(path).map_err(|e| StoreError::io(path, e))?;
    import_xol(&bytes)
}

/// Like [`import_xol`] but also reports what was skipped.
pub fn import_xol_with_report(bytes: &[u8]) -> Result<(Profile, ImportReport)> {
    if bytes.len() < HEADER_LEN {
        return corrupt(format!("file too short for header ({} bytes)", bytes.len()));
    }
    if &bytes[..11] != MAGIC {
        return Err(StoreError::BadFormat(
            "missing XMSolitaire signature".into(),
        ));
    }
    let h = &bytes[..HEADER_LEN];
    let names_sec = Section::read(h, 16);
    let log_sec = Section::read(h, 32);
    let save_sec = Section::read(h, 48);
    if names_sec.stride < 1 {
        return corrupt("name struct size is 0");
    }
    if (log_sec.stride as usize) < STAT_LEN {
        return corrupt(format!("log struct size {} < {STAT_LEN}", log_sec.stride));
    }
    if (save_sec.stride as usize) < MOVE_LEN {
        return corrupt(format!("save struct size {} < {MOVE_LEN}", save_sec.stride));
    }
    let mut report = ImportReport::default();

    // Names.
    let a = names_sec.slice(bytes, "name")?;
    let mut names: Vec<String> = Vec::new();
    let mut p = 0usize;
    for _ in 0..names_sec.num {
        let Some(&n) = a.get(p) else {
            return corrupt("name table truncated");
        };
        p += names_sec.stride as usize;
        let end = p + n as usize * 2;
        if end > a.len() {
            return corrupt("name table truncated");
        }
        let units: Vec<u16> = a[p..end]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        names.push(String::from_utf16_lossy(&units));
        p = end;
    }
    if names.len() > 0x10000 {
        return Err(StoreError::TooManyNames);
    }

    // Log.
    let a = log_sec.slice(bytes, "log")?;
    if log_sec.num as u64 * log_sec.stride as u64 > log_sec.len as u64 {
        return corrupt("log record count exceeds log section length");
    }
    let mut log = Vec::with_capacity(log_sec.num as usize);
    for i in 0..log_sec.num as usize {
        let o = i * log_sec.stride as usize;
        match read_stat(&a[o..o + STAT_LEN], &names) {
            Some(r) => log.push(r),
            None => report.skipped_log_records += 1,
        }
    }

    // Saved positions (lenient: stop at first inconsistency, like findPosition).
    let a = save_sec.slice(bytes, "save")?;
    let mut saved: Vec<SavedGame> = Vec::new();
    let mut p = 0usize;
    for _ in 0..save_sec.num {
        let stat_at = p;
        p += log_sec.stride as usize;
        if p + 4 > a.len() {
            report.save_section_truncated = true;
            break;
        }
        let n = u32_at(a, p);
        if n > MAXMEM {
            report.save_section_truncated = true;
            break;
        }
        p += 4;
        let end = p as u64 + n as u64 * save_sec.stride as u64;
        if end > a.len() as u64 {
            report.save_section_truncated = true;
            break;
        }
        let Some(record) = read_stat(&a[stat_at..stat_at + STAT_LEN], &names) else {
            report.skipped_saves += 1;
            p = end as usize;
            continue;
        };
        let history = (0..n as usize)
            .map(|i| {
                let m = &a[p + i * save_sec.stride as usize..];
                SavedMove {
                    src: m[0],
                    dest: m[1],
                    ind: m[2],
                    move_rel: m[3],
                }
            })
            .collect();
        p = end as usize;
        saved.push(SavedGame { record, history });
    }

    let mut profile = Profile::in_memory();
    profile.game_names = names;
    profile.log = log;
    profile.saved = saved;
    // Round-trip through JSON so de-duplication/normalisation is applied.
    let profile = Profile::from_json(&profile.to_json()?)?;
    Ok((profile, report))
}

/// Test-only writer reproducing `TplayerFile::create/addRecord/saveName/
/// saveGameStat/savePosition/deletePosition` byte for byte on an in-memory file.
#[cfg(test)]
pub(crate) mod writer {
    use super::*;

    const NAME: usize = 0;
    const LOG: usize = 1;
    const SAVE: usize = 2;

    pub struct XolWriter {
        pub file: Vec<u8>,
        /// words: for each of 3 sections: offset, len, num, struct
        pub w: [u32; 12],
        pub nsection: u8,
    }

    impl XolWriter {
        /// `TplayerFile::create`.
        pub fn create() -> Self {
            let mut x = XolWriter {
                file: Vec::new(),
                w: [0; 12],
                nsection: 3,
            };
            for s in 0..3 {
                x.w[s * 4] = HEADER_LEN as u32;
            }
            x.w[3] = 2; // nameStruct
            x.w[7] = 20; // logStruct
            x.w[11] = 4; // saveStruct
            x.file = x.header();
            x
        }

        pub fn header(&self) -> Vec<u8> {
            let mut h = Vec::new();
            h.extend_from_slice(b"XMSolitaire");
            h.push(self.nsection);
            h.extend_from_slice(&1u16.to_le_bytes()); // version
            h.extend_from_slice(&(HEADER_LEN as u16).to_le_bytes());
            for v in self.w {
                h.extend_from_slice(&v.to_le_bytes());
            }
            assert_eq!(h.len(), HEADER_LEN);
            h
        }

        fn write_at(&mut self, off: usize, data: &[u8]) {
            if self.file.len() < off + data.len() {
                self.file.resize(off + data.len(), 0);
            }
            self.file[off..off + data.len()].copy_from_slice(data);
        }

        /// `TplayerFile::addRecord`.
        pub fn add_record(&mut self, section: usize, data: &[u8]) {
            let len = data.len() as u32;
            let i = section * 4;
            let offset = self.w[i] + self.w[i + 1];
            self.w[i + 1] += len;
            self.w[i + 2] += 1;
            let in_place = section + 1 >= self.nsection as usize || offset + len <= self.w[i + 4];
            if in_place {
                self.write_at(offset as usize, data);
                let h = self.header();
                self.write_at(0, &h);
            } else {
                let incr = len.max(2048);
                for s in section + 1..self.nsection as usize {
                    self.w[s * 4] += incr;
                }
                let file_size = self.file.len().max(offset as usize);
                let mut a = self.file.clone();
                a.resize(file_size, 0);
                let mut out = a[..offset as usize].to_vec();
                let h = self.header();
                out[..HEADER_LEN].copy_from_slice(&h);
                out.extend_from_slice(data);
                out.resize((offset + incr) as usize, 0);
                out.extend_from_slice(&a[offset as usize..file_size]);
                self.file = out;
            }
        }

        fn names(&self) -> Vec<String> {
            let off = self.w[0] as usize;
            let len = self.w[1] as usize;
            let a = &self.file[off..off + len];
            let mut p = 0;
            let mut v = Vec::new();
            for _ in 0..self.w[2] {
                let n = a[p] as usize;
                p += self.w[3] as usize;
                let u: Vec<u16> = a[p..p + 2 * n]
                    .chunks(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                v.push(String::from_utf16(&u).unwrap());
                p += 2 * n;
            }
            v
        }

        /// `TplayerFile::saveName`; returns the name id.
        pub fn save_name(&mut self, s: &str) -> usize {
            if let Some(i) = self.names().iter().position(|n| n == s) {
                return i;
            }
            let mut units: Vec<u16> = s.encode_utf16().collect();
            units.truncate(255);
            let mut buf = vec![units.len() as u8, 0];
            for u in &units {
                buf.extend_from_slice(&u.to_le_bytes());
            }
            self.add_record(NAME, &buf);
            self.w[2] as usize - 1
        }

        pub fn stat_bytes(name_id: u16, r: &GameRecord) -> Vec<u8> {
            let mut b = Vec::with_capacity(STAT_LEN);
            b.extend_from_slice(&r.seed.to_le_bytes());
            b.extend_from_slice(&(r.date.unix_timestamp() as u32).to_le_bytes());
            b.extend_from_slice(&name_id.to_le_bytes());
            b.extend_from_slice(&r.time.to_le_bytes());
            b.extend_from_slice(&r.moves.to_le_bytes());
            b.extend_from_slice(&[
                r.won as u8,
                r.wrong_move,
                r.redeal,
                r.undo,
                r.unhide,
                r.done,
            ]);
            assert_eq!(b.len(), STAT_LEN);
            b
        }

        /// `saveGameStat`.
        pub fn save_game_stat(&mut self, r: &GameRecord) {
            let id = self.save_name(&r.game);
            let b = Self::stat_bytes(id as u16, r);
            self.add_record(LOG, &b);
        }

        fn find_position(&self, game: &str, seed: u32) -> Option<(usize, usize)> {
            // returns (offset of stat record within save section, total record size)
            let id = self.names().iter().position(|n| n == game)?;
            let off = self.w[8] as usize;
            let a = &self.file[off..off + self.w[9] as usize];
            let mut p = 0;
            for _ in 0..self.w[10] {
                let start = p;
                let rseed = u32_at(a, p);
                let rid = u16_at(a, p + 8) as usize;
                p += self.w[7] as usize;
                let n = u32_at(a, p) as usize;
                p += 4 + n * self.w[11] as usize;
                if rseed == seed && rid == id {
                    return Some((start, p - start));
                }
            }
            None
        }

        /// `deletePosition`: shifts the tail down, does NOT truncate the file.
        pub fn delete_position(&mut self, game: &str, seed: u32) {
            if let Some((o, k)) = self.find_position(game, seed) {
                let base = self.w[8] as usize;
                let len = self.w[9] as usize;
                let tail: Vec<u8> = self.file[base + o + k..base + len].to_vec();
                self.write_at(base + o, &tail);
                self.w[9] -= k as u32;
                self.w[10] -= 1;
                let h = self.header();
                self.write_at(0, &h);
            }
        }

        /// `savePosition`; `moves` are `(src,dest,ind,group)` undo records.
        pub fn save_position(&mut self, r: &GameRecord, moves: &[(u8, u8, u8, i32)]) {
            self.delete_position(&r.game, r.seed);
            let id = self.save_name(&r.game);
            let mut b = Self::stat_bytes(id as u16, r);
            b.extend_from_slice(&(moves.len() as u32).to_le_bytes());
            for (i, m) in moves.iter().enumerate() {
                let rel = if i > 0 { m.3 - moves[i - 1].3 } else { 0 };
                b.extend_from_slice(&[m.0, m.1, m.2, rel as u8]);
            }
            self.add_record(SAVE, &b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::writer::XolWriter;
    use super::*;

    fn rec(game: &str, seed: u32, date: i64) -> GameRecord {
        GameRecord {
            game: game.into(),
            seed,
            date: OffsetDateTime::from_unix_timestamp(date).unwrap(),
            time: 321,
            moves: 123,
            won: seed.is_multiple_of(2),
            wrong_move: 1,
            redeal: 2,
            undo: 3,
            unhide: 4,
            done: 5,
        }
    }

    #[test]
    fn fresh_file_header_bytes() {
        let x = XolWriter::create();
        let mut exp = b"XMSolitaire".to_vec();
        exp.extend_from_slice(&[3, 1, 0, 64, 0]);
        let words: [u32; 12] = [64, 0, 0, 2, 64, 0, 0, 20, 64, 0, 0, 4];
        for w in words {
            exp.extend_from_slice(&w.to_le_bytes());
        }
        assert_eq!(x.file, exp);
        assert_eq!(x.file.len(), 64);
        let p = import_xol(&x.file).unwrap();
        assert!(p.log.is_empty() && p.saved.is_empty() && p.game_names.is_empty());
    }

    #[test]
    fn first_name_rebuilds_with_2048_gap() {
        let mut x = XolWriter::create();
        x.save_name("Ab");
        // name at 64, len 2+4=6; log/save offsets pushed by 2048.
        assert_eq!(x.w[0..4], [64, 6, 1, 2]);
        assert_eq!(x.w[4], 64 + 2048);
        assert_eq!(x.w[8], 64 + 2048);
        assert_eq!(&x.file[64..70], &[2, 0, b'A', 0, b'b', 0]);
        assert_eq!(x.file.len(), 64 + 2048);
    }

    #[test]
    fn stat_record_bytes() {
        let r = rec("G", 0x01020305, 0x11223344);
        let b = XolWriter::stat_bytes(0x0506, &r);
        assert_eq!(
            b,
            vec![
                5, 3, 2, 1, 0x44, 0x33, 0x22, 0x11, 6, 5, 0x41, 1, 123, 0, 0, 1, 2, 3, 4, 5
            ]
        );
    }

    #[test]
    fn roundtrip_log_and_positions() {
        let mut x = XolWriter::create();
        let games = ["Klondike", "Spider", "Fréçell ♠"];
        let mut expected_log = Vec::new();
        for i in 0..40u32 {
            let r = rec(games[i as usize % 3], i, 1_000_000 + i as i64);
            x.save_game_stat(&r);
            expected_log.push(r);
        }
        let r1 = rec("Spider", 77, 5);
        let r2 = rec("Klondike", 78, 6);
        let r3 = rec("New Game", 79, 7);
        x.save_position(
            &r1,
            &[(1, 2, 3, 1), (4, 5, 6, 2), (7, 8, 9, 2), (1, 1, 1, 5)],
        );
        x.save_position(&r2, &[]);
        x.save_position(&r3, &[(9, 9, 9, 1)]);
        // re-save r1 (delete + append), then delete r2
        x.save_position(&r1, &[(1, 2, 3, 1)]);
        x.delete_position("Klondike", 78);
        let (p, rep) = import_xol_with_report(&x.file).unwrap();
        assert_eq!(rep, ImportReport::default());
        assert_eq!(p.log, expected_log);
        assert_eq!(
            p.game_names,
            vec!["Klondike", "Spider", "Fréçell ♠", "New Game"]
        );
        assert_eq!(p.saved.len(), 2);
        assert_eq!(p.get_position("Klondike", 78), None);
        let s3 = p.get_position("New Game", 79).unwrap();
        assert_eq!(s3.record, r3);
        assert_eq!(
            s3.history,
            vec![SavedMove {
                src: 9,
                dest: 9,
                ind: 9,
                move_rel: 0
            }]
        );
        let s1 = p.get_position("Spider", 77).unwrap();
        assert_eq!(s1.history.len(), 1);
    }

    #[test]
    fn move_rel_is_group_delta() {
        let mut x = XolWriter::create();
        x.save_position(
            &rec("G", 1, 1),
            &[(1, 2, 3, 1), (4, 5, 6, 2), (7, 8, 9, 2), (1, 1, 1, 5)],
        );
        let p = import_xol(&x.file).unwrap();
        let rel: Vec<u8> = p.saved[0].history.iter().map(|m| m.move_rel).collect();
        assert_eq!(rel, vec![0, 1, 0, 3]);
    }

    #[test]
    fn many_names_force_second_rebuild() {
        let mut x = XolWriter::create();
        let mut exp = Vec::new();
        for i in 0..200 {
            let name = format!("A fairly long game name number {i:04}");
            x.save_game_stat(&rec(&name, i, 100 + i as i64));
            exp.push(name);
        }
        assert!(x.w[1] > 2048);
        let p = import_xol(&x.file).unwrap();
        assert_eq!(p.game_names, exp);
        assert_eq!(p.log.len(), 200);
    }

    #[test]
    fn long_names_truncated_to_255_units() {
        let mut x = XolWriter::create();
        let long = "x".repeat(300);
        x.save_game_stat(&rec(&long, 1, 1));
        let p = import_xol(&x.file).unwrap();
        assert_eq!(p.game_names[0].len(), 255);
    }

    #[test]
    fn unknown_name_id_is_skipped() {
        let mut x = XolWriter::create();
        x.save_game_stat(&rec("A", 1, 1));
        // append a log record with a bogus name id
        let bad = XolWriter::stat_bytes(9, &rec("A", 2, 2));
        x.add_record(1, &bad);
        let (p, rep) = import_xol_with_report(&x.file).unwrap();
        assert_eq!(p.log.len(), 1);
        assert_eq!(rep.skipped_log_records, 1);
    }

    #[test]
    fn corrupt_inputs_error_not_panic() {
        assert!(import_xol(b"").is_err());
        assert!(import_xol(b"XMSolitaire").is_err());
        assert!(matches!(
            import_xol(&[0u8; 64]),
            Err(StoreError::BadFormat(_))
        ));
        let mut x = XolWriter::create();
        for i in 0..5 {
            x.save_game_stat(&rec("Game", i, 10));
        }
        x.save_position(&rec("Game", 99, 10), &[(1, 2, 3, 1); 4]);
        let good = x.file.clone();
        assert!(import_xol(&good).is_ok());
        // Every truncation must be handled without panicking.
        for n in 0..good.len() {
            let _ = import_xol(&good[..n]);
        }
        // Every single-byte corruption, too.
        for i in 0..good.len().min(3000) {
            let mut b = good.clone();
            b[i] ^= 0xff;
            let _ = import_xol(&b);
            b[i] = 0xff;
            let _ = import_xol(&b);
        }
        // Huge counts.
        let mut b = good.clone();
        b[24..28].copy_from_slice(&u32::MAX.to_le_bytes()); // nameNum
        assert!(import_xol(&b).is_err());
        let mut b = good.clone();
        b[40..44].copy_from_slice(&u32::MAX.to_le_bytes()); // logNum
        assert!(import_xol(&b).is_err());
        let mut b = good.clone();
        b[32..36].copy_from_slice(&u32::MAX.to_le_bytes()); // logOffset overflow
        assert!(import_xol(&b).is_err());
        // Bad struct sizes.
        let mut b = good.clone();
        b[44..48].copy_from_slice(&5u32.to_le_bytes());
        assert!(import_xol(&b).is_err());
    }

    #[test]
    fn truncated_save_section_is_lenient() {
        let mut x = XolWriter::create();
        x.save_game_stat(&rec("Game", 1, 10));
        x.save_position(&rec("Game", 2, 10), &[(1, 2, 3, 1); 4]);
        let mut b = x.file.clone();
        // claim 1000 moves in the saved game
        let save_off = x.w[8] as usize;
        let n_at = save_off + 20;
        b[n_at..n_at + 4].copy_from_slice(&1000u32.to_le_bytes());
        let (p, rep) = import_xol_with_report(&b).unwrap();
        assert!(rep.save_section_truncated);
        assert_eq!(p.log.len(), 1);
        assert!(p.saved.is_empty());
    }

    #[test]
    fn import_xol_file_reads_disk() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a.xol");
        let mut x = XolWriter::create();
        x.save_game_stat(&rec("A", 1, 1));
        std::fs::write(&f, &x.file).unwrap();
        assert_eq!(import_xol_file(&f).unwrap().log.len(), 1);
        assert!(import_xol_file(d.path().join("missing")).is_err());
    }
}
