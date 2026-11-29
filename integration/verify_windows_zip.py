"""Verify the packaged files directly from the Windows ZIP."""

import hashlib
from pathlib import Path
import sys
from zipfile import ZipFile


def verify(path, root, revision):
    prefix = root + "/"
    with ZipFile(path) as archive:
        files = [entry.filename for entry in archive.infolist() if not entry.is_dir()]
        if any(not name.startswith(prefix) for name in files) or len(files) != len(set(files)):
            raise ValueError("Unexpected ZIP root or duplicate file")
        manifest = prefix + "MANIFEST-SHA256.txt"
        expected = {}
        for line in archive.read(manifest).decode("utf-8").splitlines():
            digest, name = line.split("  ", 1)
            if prefix + name in expected:
                raise ValueError(f"Duplicate manifest entry: {name}")
            expected[prefix + name] = digest
        actual = set(files) - {manifest}
        if actual != set(expected):
            raise ValueError(f"ZIP/manifest mismatch: missing {sorted(set(expected) - actual)}, "
                             f"unlisted {sorted(actual - set(expected))}")
        for name, digest in expected.items():
            if hashlib.sha256(archive.read(name)).hexdigest() != digest:
                raise ValueError(f"ZIP hash mismatch: {name}")
        for name in ("language/languages.txt", "language/british.txt",
                     "language/english_base.txt", "config/settings.cfg"):
            if prefix + name not in actual:
                raise ValueError(f"Required ZIP entry missing: {name}")
        if revision not in archive.read(prefix + "README.txt").decode("utf-8").splitlines():
            raise ValueError("README build revision does not match the expected commit")
        print(f"Verified {len(actual)} ZIP files, required locale entries, and build revision {revision}")


if __name__ == "__main__":
    verify(Path(sys.argv[1]), sys.argv[2], sys.argv[3])
