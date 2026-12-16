//! Format des sauvegardes de la SRAM : record et emplacements, sans émulateur.
/// Octets de la SRAM écrits par le jeu : record et emplacements de sauvegarde.
pub(crate) const SAVED: usize = crate::script::SAVE_SLOTS * 1024;

pub(crate) fn record(bytes: &[u8]) -> Option<u32> {
    if bytes.len() < 12 {
        return None;
    }
    let word = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let score = word(4);
    (word(0) == 0x41474237 && score <= 32000 && word(8) == word(0) ^ score).then_some(score)
}

/// Octets de la SRAM écrits par le jeu : record et emplacements de sauvegarde.
pub(crate) fn blank(a: &[u8]) -> bool {
    a.iter().all(|&b| b == 0xff) || a.iter().all(|&b| b == 0)
}

/// Un emplacement à partir de sa progression : vide, ou progression valide
/// suivie d’un inventaire facultatif.
pub(crate) fn slot_recognized(a: &[u8]) -> bool {
    if blank(a) {
        return true;
    }
    let word = |i: usize| u32::from_le_bytes(a[i * 4..i * 4 + 4].try_into().unwrap());
    if !blank(&a[400..])
        && !(blank(&a[536..])
            && word(100) == 0x494e5631
            && (101..133).all(|i| word(i) <= 32000)
            && (101..133).fold(word(100), |sum, i| (sum ^ word(i)).wrapping_mul(16777619)) == word(133))
    {
        return false;
    }
    word(0) == 0x50524731
        && (word(2) < 32 || word(2) == u32::MAX)
        && (3..99).all(|i| i % 3 != 2 || word(i) <= 32000)
        && (3..99).fold(word(0) ^ word(1) ^ word(2), |sum, i| {
            (sum ^ word(i)).wrapping_mul(16777619)
        }) == word(99)
}

pub(crate) fn recognized(bytes: &[u8]) -> bool {
    if bytes.len() != 32768 || record(bytes).is_none() || !blank(&bytes[SAVED..]) {
        return false;
    }
    (0..crate::script::SAVE_SLOTS).all(|n| {
        let base = n * 1024;
        (n == 0 || blank(&bytes[base..base + 12])) && slot_recognized(&bytes[base + 12..base + 1024])
    })
}
