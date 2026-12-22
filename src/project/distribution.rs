use super::*;

pub fn release(p: &Value) -> io::Result<bool> {
    let (name, version) = profile(p)?;
    let base = format!(".atelier-{}", std::process::id());
    fs::create_dir(&base)?;
    let moteur = Moteur::lire(p).map_err(io::Error::other)?;
    let result = export_mode(p, Target::Release, None).and_then(|_| build_mode(Target::Release, moteur));
    let result=result.and_then(|ok|{
        if ok{
            let rom=fs::read(Target::Release.rom(moteur))?;
            let file=format!("{name}.{}",moteur.extension());
            let digest=gtk::glib::compute_checksum_for_data(gtk::glib::ChecksumType::Sha256,&rom).ok_or_else(||io::Error::other("SHA-256 indisponible"))?;
            let mut scenes=serde_json::Map::new();
            for scene in p["scene"].as_object().into_iter().flat_map(|s|s.keys()){
                let flat=crate::instances::expand(p,scene,true).map_err(io::Error::other)?;
                let budget=crate::sprites::budget(p,&flat.nodes);
                scenes.insert(scene.clone(),serde_json::json!({"sprites_estimes":budget.hardware,"vram_sprites_estimee":budget.vram}));
            }
            let report=serde_json::json!({"edi":env!("CARGO_PKG_VERSION"),"fichier":file,"version":version,"octets":rom.len(),"sha256":digest.as_str(),"scenes":scenes});
            if name!="distribution"{
                fs::write(format!("{base}/copie"),&rom)?;
                fs::rename(format!("{base}/copie"),format!("distribution/{file}"))?;
            }
            fs::write(format!("{base}/credits.txt"),crate::packages::credits(p))?;
            fs::rename(format!("{base}/credits.txt"),"distribution/credits.txt")?;
            fs::write(format!("{base}/rapport.json"),serde_json::to_vec_pretty(&report)?)?;
            fs::rename(format!("{base}/rapport.json"),"distribution/rapport.json")?;
        }
        Ok(ok)
    });
    let _ = fs::remove_dir_all(base);
    result
}
pub fn profile(p: &Value) -> io::Result<(&str, &str)> {
    let name = p["distribution"]["name"].as_str().unwrap_or("distribution");
    let version = p["distribution"]["version"].as_str().unwrap_or("1.0.0");
    if !valid(name)
        || version.is_empty()
        || version.len() > 32
        || !version
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c))
    {
        return Err(io::Error::other(
            "Profil invalide · nom en minuscules sans extension, version de 1 à 32 caractères",
        ));
    }
    Ok((name, version))
}
