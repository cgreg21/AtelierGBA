//! Partition : notes libres par piste (début, longueur, hauteur), sans motifs ni lignes.
//! Chaque piste joue un instrument, une note à la fois. Elle est convertie en morceau
//! pour la lecture et l’export XM.
use crate::module::{Instrument, Pattern, Song, KEY_OFF, MAX_CHANNELS};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Hauteurs extrêmes, comme les notes du tracker (1 = C-0).
pub const PITCH_MIN: u8 = 1;
pub const PITCH_MAX: u8 = 96;
/// Longueur maximale d’une partition, en temps.
pub const LENGTH_MAX: usize = 512;
const TRACK_NAMES: [&str; 4] = ["Piano", "Basse", "Batterie", "Cordes"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Note {
    pub start: usize,
    pub len: usize,
    pub pitch: u8,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Track {
    pub name: String,
    /// Instrument de la piste, 1-based dans `Score::instruments`.
    pub inst: u8,
    pub notes: Vec<Note>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Score {
    pub bpm: u8,
    /// Nombre de temps de la partition.
    pub length: usize,
    pub tracks: Vec<Track>,
    pub instruments: Vec<Instrument>,
}

impl Score {
    /// Partition vide : quatre pistes, un instrument par piste.
    pub fn new(instruments: Vec<Instrument>) -> Self {
        let tracks = TRACK_NAMES
            .iter()
            .enumerate()
            .map(|(i, name)| Track {
                name: name.to_string(),
                inst: (i + 1).min(instruments.len().max(1)) as u8,
                notes: vec![],
            })
            .collect();
        Score {
            bpm: 125,
            length: 64,
            tracks,
            instruments,
        }
    }

    /// Vérifie les bornes : pistes, longueurs, hauteurs, instruments, notes sans chevauchement.
    pub fn check(&self) -> Result<(), String> {
        if !(1..=MAX_CHANNELS).contains(&self.tracks.len()) {
            return Err(format!("De 1 à {MAX_CHANNELS} pistes"));
        }
        if !(1..=LENGTH_MAX).contains(&self.length) {
            return Err(format!("Longueur de 1 à {LENGTH_MAX} temps"));
        }
        for t in &self.tracks {
            if t.inst as usize > self.instruments.len() {
                return Err(format!("Instrument inconnu dans « {} »", t.name));
            }
            let mut notes: Vec<&Note> = t.notes.iter().collect();
            notes.sort_by_key(|n| n.start);
            let mut end = 0;
            for n in notes {
                if !(PITCH_MIN..=PITCH_MAX).contains(&n.pitch) || n.len == 0 || n.start + n.len > self.length {
                    return Err(format!("Note hors limites dans « {} »", t.name));
                }
                if n.start < end {
                    return Err(format!("Notes qui se chevauchent dans « {} »", t.name));
                }
                end = n.start + n.len;
            }
        }
        Ok(())
    }

    /// Note de la piste qui couvre le temps `t` à la hauteur `pitch`, avec son indice.
    pub fn hit(&self, track: usize, t: usize, pitch: u8) -> Option<usize> {
        self.tracks
            .get(track)?
            .notes
            .iter()
            .position(|n| n.pitch == pitch && n.start <= t && t < n.start + n.len)
    }

    /// Vrai si les temps [start, start+len) sont libres sur la piste, sans compter `except`.
    pub fn is_free(&self, track: usize, start: usize, len: usize, except: Option<usize>) -> bool {
        if start + len > self.length {
            return false;
        }
        self.tracks.get(track).is_some_and(|tr| {
            tr.notes
                .iter()
                .enumerate()
                .all(|(i, n)| Some(i) == except || n.start + n.len <= start || start + len <= n.start)
        })
    }

    /// Pose une note si la place est libre ; renvoie son indice.
    pub fn put(&mut self, track: usize, start: usize, len: usize, pitch: u8) -> Option<usize> {
        if !self.is_free(track, start, len, None) {
            return None;
        }
        let notes = &mut self.tracks[track].notes;
        notes.push(Note { start, len, pitch });
        Some(notes.len() - 1)
    }

    /// Retire la note couvrant `t` à la hauteur `pitch` ; renvoie la note retirée.
    pub fn remove_at(&mut self, track: usize, t: usize, pitch: u8) -> Option<Note> {
        let i = self.hit(track, t, pitch)?;
        Some(self.tracks[track].notes.remove(i))
    }

    /// Déplace la note commençant en `start` de `dt` temps et `dp` hauteurs, sur la même piste.
    pub fn move_note(&mut self, track: usize, start: usize, dt: isize, dp: isize) -> bool {
        let Some(i) = self.tracks.get(track).and_then(|t| t.notes.iter().position(|n| n.start == start)) else {
            return false;
        };
        let note = self.tracks[track].notes[i].clone();
        let ns = start as isize + dt;
        let np = note.pitch as isize + dp;
        if ns < 0 || !(PITCH_MIN as isize..=PITCH_MAX as isize).contains(&np) {
            return false;
        }
        let ns = ns as usize;
        if !self.is_free(track, ns, note.len, Some(i)) {
            return false;
        }
        self.tracks[track].notes[i] = Note {
            start: ns,
            pitch: np as u8,
            ..note
        };
        true
    }

    /// Règle la fin de la musique ; les notes qui dépassent sont coupées, ou retirées.
    pub fn set_length(&mut self, n: usize) {
        let len = n.clamp(1, LENGTH_MAX);
        self.length = len;
        for track in &mut self.tracks {
            track.notes.retain(|note| note.start < len);
            for note in &mut track.notes {
                note.len = note.len.min(len - note.start);
            }
        }
    }

    /// Change la longueur de la note commençant en `start`, si elle reste libre.
    pub fn resize_note(&mut self, track: usize, start: usize, len: usize) -> bool {
        let Some(i) = self.tracks.get(track).and_then(|t| t.notes.iter().position(|n| n.start == start)) else {
            return false;
        };
        if len == 0 || !self.is_free(track, start, len, Some(i)) {
            return false;
        }
        self.tracks[track].notes[i].len = len;
        true
    }
}

/// Lit une partition stockée : le morceau avec la partition sous `score`, ou la partition seule.
pub fn read(v: &Value) -> Option<Score> {
    let raw = if v.get("tracks").is_some() {
        v.clone()
    } else {
        v.get("score")?.clone()
    };
    serde_json::from_value::<Score>(raw).ok().filter(|s| s.check().is_ok())
}

/// Écrit la partition : le morceau jouable (format module), avec la partition sous `score`.
pub fn write(s: &Score) -> Value {
    let mut v = crate::module::value(&to_song(s));
    v["score"] = serde_json::to_value(s).unwrap_or_default();
    v
}

/// Morceau jouable : un canal par piste, une case par début de note, une fin explicite (KEY_OFF).
/// Les notes qui se chevauchent sont ignorées ; `check` les refuse en amont.
pub fn to_song(score: &Score) -> Song {
    let mut pattern = Pattern::empty(score.length);
    let channels = score.tracks.len().clamp(1, MAX_CHANNELS);
    for (ch, track) in score.tracks.iter().take(channels).enumerate() {
        let mut notes: Vec<&Note> = track.notes.iter().collect();
        notes.sort_by_key(|n| n.start);
        let mut free_from = 0;
        for n in notes {
            if n.start < free_from || n.start >= score.length || n.len == 0 {
                continue;
            }
            let end = (n.start + n.len).min(score.length);
            pattern.set(n.start, ch, [n.pitch, track.inst, 0, 0, 0]);
            if end < score.length {
                pattern.set(end, ch, [KEY_OFF, 0, 0, 0, 0]);
            }
            free_from = end;
        }
    }
    Song {
        module: 1,
        title: String::new(),
        channels,
        speed: 6,
        bpm: score.bpm,
        order: vec![0],
        restart: 0,
        patterns: vec![pattern],
        instruments: score.instruments.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inst() -> Vec<Instrument> {
        crate::module::library()
    }

    #[test]
    fn notes_become_start_and_end_steps() {
        let mut s = Score::new(inst());
        s.tracks[0].notes.push(Note { start: 2, len: 3, pitch: 49 });
        assert!(s.check().is_ok());
        let song = to_song(&s);
        assert_eq!(song.channels, 4);
        assert_eq!(song.patterns[0].get(2, 0), [49, 1, 0, 0, 0]);
        assert_eq!(song.patterns[0].get(5, 0), [KEY_OFF, 0, 0, 0, 0]);
        assert_eq!(song.patterns[0].get(3, 0), [0; 5]);
    }

    #[test]
    fn overlaps_are_rejected() {
        let mut s = Score::new(inst());
        s.tracks[1].notes.push(Note { start: 0, len: 4, pitch: 40 });
        s.tracks[1].notes.push(Note { start: 2, len: 2, pitch: 44 });
        assert!(s.check().is_err());
    }

    #[test]
    fn stored_form_is_a_playable_song_with_the_score() {
        let mut s = Score::new(inst());
        s.put(1, 4, 2, 45);
        let v = write(&s);
        assert!(crate::module::is_song(&v));
        assert!(crate::module::check_value(&v));
        assert_eq!(read(&v), Some(s.clone()));
        assert_eq!(read(&serde_json::to_value(&s).unwrap()), Some(s));
    }

    #[test]
    fn score_round_trips_through_json() {
        let mut s = Score::new(inst());
        s.tracks[2].notes.push(Note { start: 8, len: 4, pitch: 52 });
        let v = serde_json::to_value(&s).unwrap();
        let back: Score = serde_json::from_value(v).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn put_finds_and_removes_notes() {
        let mut s = Score::new(inst());
        assert!(s.put(0, 4, 2, 40).is_some());
        assert!(s.put(0, 5, 1, 41).is_none(), "la place est prise");
        assert_eq!(s.hit(0, 5, 40), Some(0));
        assert_eq!(s.hit(0, 5, 41), None);
        assert_eq!(s.remove_at(0, 4, 40).map(|n| n.pitch), Some(40));
        assert!(s.tracks[0].notes.is_empty());
    }

    #[test]
    fn set_length_cuts_notes_at_the_end() {
        let mut s = Score::new(inst());
        s.put(0, 2, 3, 40);
        s.put(0, 8, 2, 42);
        s.set_length(4);
        assert_eq!(s.length, 4);
        assert_eq!(s.tracks[0].notes, vec![Note { start: 2, len: 2, pitch: 40 }]);
        assert!(s.check().is_ok());
    }

    #[test]
    fn move_and_resize_respect_space() {
        let mut s = Score::new(inst());
        s.put(0, 0, 2, 40);
        s.put(0, 6, 2, 42);
        assert!(s.move_note(0, 0, 3, 0), "libre entre 3 et 5");
        assert!(!s.move_note(0, 3, 3, 0), "touche la note suivante");
        assert!(s.resize_note(0, 3, 3));
        assert!(!s.resize_note(0, 3, 4), "dépasse sur la note suivante");
        assert!(!s.move_note(0, 3, -4, 0), "sort de la partition");
        assert!(s.move_note(0, 3, 0, 5), "change de hauteur sans bouger");
        assert_eq!(s.tracks[0].notes[0].pitch, 45);
        assert!(s.check().is_ok());
    }
}
