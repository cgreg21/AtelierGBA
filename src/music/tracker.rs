//! Trois voix MOD, canal quatre réservé au tempo et aux sauts de motif.
use super::*;
pub(crate) use crate::services::tracker_format::*;
#[cfg(test)]
use serde_json::json;
#[test]
fn three_tracks() {
    let mut v = json!({"bpm": 125, "tracks": [vec![1; 16], vec![0; 16], vec![0; 16]], "instruments": [0, 1, 2]});
    v["tracks"][2][0] = 4.into();
    assert!(valid_song(&v));
    let b = module(&v);
    assert_eq!(b[1084 + 10], 0x30);
    assert_eq!(&b[1098..1100], &[15, 125]);
    assert_eq!(preview(&v).len(), 44 + 16 * 1920);
    v["tracks"][1] = json!([]);
    assert!(!valid_song(&v));
}

pub fn import(history: Rc<tools::History>, button: &gtk::Button, refresh: Rc<dyn Fn()>, status: gtk::Label) {
    let parent = button.root().and_downcast::<gtk::Window>();
    let dialog = gtk::FileChooserNative::new(
        Some("Importer un effet WAV"),
        parent.as_ref(),
        gtk::FileChooserAction::Open,
        None,
        None,
    );
    let filter = gtk::FileFilter::new();
    filter.add_pattern("*.wav");
    filter.add_pattern("*.WAV");
    dialog.add_filter(&filter);
    dialog.connect_response(move |d, r| {
        if r != gtk::ResponseType::Accept {
            return;
        }
        let v = d.file().and_then(|f| f.path()).and_then(|path| {
            let meta = std::fs::metadata(&path).ok()?;
            if !meta.is_file() || meta.len() > 8 * 1024 * 1024 {
                return None;
            }
            convert(&std::fs::read(path).ok()?)
        });
        if let Some(v) = v {
            history.checkpoint();
            history.replace(v);
            refresh();
            status.set_text("WAV converti · Écouter pour vérifier, Annuler pour revenir");
        } else {
            status.set_text("WAV PCM mono ou stéréo, 8 ou 16 bits, 8–192 kHz, 10 s et 8 Mio maximum");
        }
    });
    dialog.show();
}
#[test]
fn import_pcm() {
    let b = pcm(&[0, 128, 255, 42]);
    let mut v = convert(&b).unwrap();
    assert!(sample_valid(&v));
    assert_eq!(sample(&v), b);
    v["gain"] = 0.into();
    assert_eq!(&sample(&v)[44..], &[128; 4]);
    for i in 0..b.len() {
        assert!(convert(&b[..i]).is_none());
    }
}
