"""Construit une archive des sources publiques et des modèles, sans projets de travail."""
import hashlib
from pathlib import Path
import tarfile
import tomllib

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
prefix = "atelier-gba-" + version
out = root / "dist"
out.mkdir(exist_ok=True)
archive = out / (prefix + ".tar.gz")
include = [
    "Cargo.toml", "Cargo.lock", "atelier-gba", "install-linux.sh", "devkitarm.lock",
    "README.md", "GUIDE.md", "BALISES.md", "RELAIS.md", "ROADMAP*.md",
    "src/**/*.rs", "src/*.css", "src/*.hpp", "plugin/Cargo.toml", "plugin/src/*.rs",
    "exemples/plugins/inutilises/Cargo.toml", "exemples/plugins/inutilises/src/*.rs",
    "templates/*.json", "exemples/*.gba", "exemples/balises-rapport.json",
    "tests/*.json", "tests/*.py", "tests/*.sh", "packaging/source.py"
]
def clean(info):
    info.uid = info.gid = info.mtime = 0
    info.uname = info.gname = ""
    return info
with tarfile.open(archive, "w:gz", dereference=True) as tar:
    def add(source, destination):
        if not source.is_file() or source.is_symlink():
            raise ValueError(source)
        tar.add(source, arcname=f"{prefix}/{destination}", recursive=False, filter=clean)
    for pattern in include:
        for source in sorted(root.glob(pattern)):
            add(source, source.relative_to(root))
    add(root / "tests/atelier04.json", "projet.json")
    for name in ("ascension", "luciole", "sommet", "aventure"):
        add(root / f"templates/{name}.json", f"projets/{name}/projet.json")
    add(root / "templates/balises.json", "projets/initiation/projet.json")
digest = hashlib.sha256(archive.read_bytes()).hexdigest()
archive.with_suffix(".gz.sha256").write_text(f"{digest}  {archive.name}\n")
print(archive, digest)
